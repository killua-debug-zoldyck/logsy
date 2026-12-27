//! The Metrics chart of the Metrics tab: reading the series and taking them
//! over. Its thread is its own, so that reading holds up nothing else.

use std::sync::Arc;

use logsy_analytics::AggregationLimits;
use logsy_parser::ProfileLimits;

use crate::metrics::{MetricsAnswer, MetricsProblem, MetricsRequest, read};
use crate::{
    ActiveMetrics, MetricsShape, MetricsStage, MetricsTab, Orchestrator, OrchestratorConfig,
    OrchestratorError, Progress, SessionError, TabContent, TabId, TaskOutcome, TaskUpdate,
    UpdateKind, UpdateSignal, ViewId, Workbench,
};

/// One: a reading reads every chosen source, so two at once would only
/// share the disk. One on a share that does not answer holds it until the
/// read returns, and the next one waits.
const WORKERS: usize = 1;
/// A reading that replaces one that still ends, and the drop of the old
/// series.
const WAITING_TASKS: usize = 4;
/// Answers that can wait.
const WAITING_ANSWERS: usize = 8;

const READ: ViewId = ViewId::from_raw(0);
/// Drops old series, whose frozen sources hold file handles: closing the
/// last handle of a file on a share that does not answer can block.
const DROP: ViewId = ViewId::from_raw(1);

/// The Metrics chart and its thread.
pub(super) struct Charting {
    pub(super) tasks: Orchestrator<MetricsAnswer>,
    pub(super) current: Option<ActiveMetrics>,
}

impl Charting {
    pub(super) fn start(signal: Arc<UpdateSignal>) -> Result<Self, OrchestratorError> {
        let config = OrchestratorConfig::new(WORKERS, WAITING_TASKS, WAITING_ANSWERS)?;
        Ok(Self {
            tasks: Orchestrator::start_waking(config, signal)?,
            current: None,
        })
    }

    pub(super) fn shutdown(self) {
        self.tasks.shutdown();
    }

    /// Drops the chart and cancels its reading.
    fn forget(&mut self) {
        self.tasks.close_view(READ);
        if let Some(mut current) = self.current.take() {
            self.drop_series(&mut current);
        }
    }

    /// Drops the series of `current` on the worker. If the queue is full they
    /// are dropped here.
    fn drop_series(&mut self, current: &mut ActiveMetrics) {
        if let Some(charted) = current.charted.take() {
            let _ = self.tasks.submit(DROP, move |_| {
                drop(charted);
                TaskOutcome::Cancelled
            });
        }
    }
}

/// The Metrics chart. There is at most one Metrics tab.
impl Workbench {
    /// Shows the Metrics tab, after adding one if there is none
    /// ([`Session::open_metrics`](crate::Session::open_metrics)). It is read
    /// in [`poll`](Self::poll) once it has a metric and every source with a
    /// profile is open or has failed, if any source has one.
    ///
    /// # Errors
    ///
    /// As [`Session::open_metrics`](crate::Session::open_metrics).
    pub fn open_metrics(&mut self) -> Result<TabId, SessionError> {
        let tab = self.session.open_metrics()?;
        self.follow_metrics_tab();
        Ok(tab)
    }

    /// The Metrics chart of the Metrics tab that was shown last.
    pub fn metrics(&self) -> Option<&ActiveMetrics> {
        self.charting.current.as_ref()
    }

    /// The same, to zoom, pan, select and choose what is drawn.
    pub fn metrics_mut(&mut self) -> Option<&mut ActiveMetrics> {
        self.charting.current.as_mut()
    }

    /// What the Metrics tab `tab` draws.
    pub fn metrics_choice(&self, tab: TabId) -> Option<&MetricsTab> {
        match self.session.tab(tab)?.content() {
            TabContent::Metrics(choice) => Some(choice),
            TabContent::Source(_) | TabContent::Timeline(_) => None,
        }
    }

    /// Keeps `choice` in the Metrics tab and reads again.
    pub fn set_metrics_choice(&mut self, choice: MetricsTab) {
        let Some(tab) = self.charting.current.as_ref().map(|current| current.tab) else {
            return;
        };
        if let Some(kept) = self.session.metrics_tab_mut(tab) {
            *kept = choice;
            self.chart_metrics_now();
        }
    }

    /// Reads the series with the sources and choices as they are now, in
    /// place of those that are there. A source that is not open yet is left
    /// out. Without a metric, nothing is read and the chart waits for one.
    pub fn chart_metrics_now(&mut self) {
        let Some(tab) = self.charting.current.as_ref().map(|current| current.tab) else {
            return;
        };
        let Some(choice) = self.metrics_choice(tab).cloned() else {
            return;
        };
        // Nothing more is taken from the old task, even if this one is
        // refused.
        self.charting.tasks.close_view(READ);
        let Some(mut current) = self.charting.current.take() else {
            return;
        };
        self.charting.drop_series(&mut current);
        current.freshness.clear();
        current.progress = Progress {
            completed: 0,
            total: None,
        };
        current.reads_distributions = current.shape().reads_distributions();
        current.stage = if choice.series.is_empty() {
            MetricsStage::Waiting
        } else {
            let request = MetricsRequest {
                sources: self.sources_to_read(),
                chosen: choice.sources,
                series: choice.series,
                range: choice.range,
                search: self.config.timeline.search,
                profiles: ProfileLimits::default(),
                regex: self.config.search.regex,
                buckets: AggregationLimits::default(),
                distributions: current.reads_distributions,
            };
            let submitted = self.charting.tasks.submit(READ, move |context| {
                let answer = read(request, context.cancellation_token(), |progress| {
                    context.report_progress(progress);
                });
                TaskOutcome::Completed(answer)
            });
            match submitted {
                Ok(_) => MetricsStage::Reading,
                Err(error) => MetricsStage::Failed(error.to_string()),
            }
        };
        self.charting.current = Some(current);
        self.signal.updated();
    }

    /// Shows `shape` of the Metrics chart. One that needs the distributions
    /// reads the series again with them, unless the reading that is there or
    /// runs has them; one that does not needs no reading, and the
    /// distributions read stay. A reading that waits, was cancelled or
    /// failed is not started: the next one reads them.
    pub fn set_metrics_shape(&mut self, shape: MetricsShape) {
        let Some(current) = self.charting.current.as_mut() else {
            return;
        };
        current.set_shape(shape);
        let lacks = shape.reads_distributions() && !current.reads_distributions;
        if lacks && matches!(current.stage, MetricsStage::Reading | MetricsStage::Read) {
            self.chart_metrics_now();
        }
    }

    /// Stops reading. Nothing of it is kept, and it does not start again by
    /// itself.
    pub fn cancel_metrics(&mut self) {
        let current = self.charting.current.as_mut();
        if let Some(current) = current.filter(|one| one.stage == MetricsStage::Reading) {
            current.stage = MetricsStage::Cancelled;
            self.charting.tasks.close_view(READ);
            self.signal.updated();
        }
    }

    /// Takes over what the task found, follows the tab that is shown, and
    /// says how the sources changed.
    pub(super) fn poll_metrics(&mut self) {
        for _ in 0..WAITING_ANSWERS {
            let Some(update) = self.charting.tasks.try_next_update() else {
                break;
            };
            self.take_series(update);
        }
        self.follow_metrics_tab();
        if self.is_reading_due() {
            self.chart_metrics_now();
        }
        self.note_changed_charted_sources();
    }

    fn take_series(&mut self, update: TaskUpdate<MetricsAnswer>) {
        let Some(current) = &mut self.charting.current else {
            return;
        };
        if update.view != READ {
            return;
        }
        current.stage = match update.kind {
            UpdateKind::Progress(progress) => {
                current.progress = progress;
                return;
            }
            UpdateKind::Finished(TaskOutcome::Completed(answer)) => match answer {
                Ok(Some(charted)) => {
                    current.take(charted);
                    return;
                }
                Ok(None) => MetricsStage::Cancelled,
                Err(MetricsProblem::Series(problem)) => MetricsStage::Invalid(problem),
                Err(MetricsProblem::Other(why)) => MetricsStage::Failed(why),
            },
            UpdateKind::Finished(TaskOutcome::Panicked) => MetricsStage::Failed(
                "Logsy failed while it read the metrics; the console has the details".to_owned(),
            ),
            UpdateKind::Finished(TaskOutcome::Cancelled) => MetricsStage::Cancelled,
            UpdateKind::Partial(_) => return,
        };
    }

    /// Keeps a chart for the Metrics tab when it is shown, and drops that of
    /// a tab that was closed.
    fn follow_metrics_tab(&mut self) {
        let current = self.charting.current.as_ref().map(|current| current.tab);
        if current.is_some_and(|tab| self.session.tab(tab).is_none()) {
            self.charting.forget();
        }
        let Some(active) = self.session.active() else {
            return;
        };
        if self.metrics_choice(active).is_some() && current != Some(active) {
            self.charting.forget();
            self.charting.current = Some(ActiveMetrics::new(active));
        }
    }

    /// Whether a chart that was never read is shown, has a metric and can be
    /// read.
    fn is_reading_due(&self) -> bool {
        let is_shown = self.charting.current.as_ref().is_some_and(|current| {
            current.stage == MetricsStage::Waiting
                && current.charted.is_none()
                && self.session.active() == Some(current.tab)
                && self
                    .metrics_choice(current.tab)
                    .is_some_and(|choice| !choice.series.is_empty())
        });
        is_shown && self.are_chosen_sources_ready()
    }

    fn note_changed_charted_sources(&mut self) {
        let Some(current) = &mut self.charting.current else {
            return;
        };
        let Some(charted) = &current.charted else {
            return;
        };
        for read in &charted.read {
            let (freshness, _) = read.freshness(&self.session, &self.sources);
            current.freshness.insert(read.source, freshness);
        }
    }
}
