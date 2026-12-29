//! The Events chart above the log: whether it is shown, what it counts,
//! counting and taking the counts over. Its thread is its own, so that
//! counting holds up nothing else.

use std::sync::Arc;

use logsy_analytics::AggregationLimits;
use logsy_parser::ProfileLimits;

use crate::frequency::{CountAnswer, CountRequest, count};
use crate::{
    ActiveFrequency, FrequencyChoice, FrequencyStage, Orchestrator, OrchestratorConfig,
    OrchestratorError, Progress, TaskOutcome, TaskUpdate, UpdateKind, UpdateSignal, ViewId,
    Workbench,
};

/// One: a count reads every chosen source, so two at once would only share
/// the disk. A count on a share that does not answer holds it until the
/// read returns, and the next one waits.
const WORKERS: usize = 1;
/// A count that replaces one that still ends, and the drop of the old
/// counts.
const WAITING_TASKS: usize = 4;
/// Answers that can wait.
const WAITING_ANSWERS: usize = 8;

pub(super) const COUNT: ViewId = ViewId::from_raw(0);
/// Drops old counts, whose frozen sources hold file handles: closing the
/// last handle of a file on a share that does not answer can block.
const DROP: ViewId = ViewId::from_raw(1);

/// The Events chart and its thread.
pub(super) struct Counting {
    pub(super) tasks: Orchestrator<CountAnswer>,
    /// The chart, from the first time it is shown on; it stays while it is
    /// hidden, so that showing it again counts nothing.
    pub(super) current: Option<ActiveFrequency>,
    /// Whether the chart is shown above the log; off until asked.
    pub(super) shown: bool,
    choice: FrequencyChoice,
}

impl Counting {
    pub(super) fn start(signal: Arc<UpdateSignal>) -> Result<Self, OrchestratorError> {
        let config = OrchestratorConfig::new(WORKERS, WAITING_TASKS, WAITING_ANSWERS)?;
        Ok(Self {
            tasks: Orchestrator::start_waking(config, signal)?,
            current: None,
            shown: false,
            choice: FrequencyChoice::default(),
        })
    }

    pub(super) fn shutdown(self) {
        self.tasks.shutdown();
    }

    /// Hides the chart, cancels its count and drops it with its choice, whose
    /// sources are of the investigation that was replaced.
    pub(super) fn forget(&mut self) {
        self.tasks.close_view(COUNT);
        if let Some(mut current) = self.current.take() {
            self.drop_counts(&mut current);
        }
        self.shown = false;
        self.choice = FrequencyChoice::default();
    }

    /// Drops the counts of `current` on the worker. If the queue is full they
    /// are dropped here.
    fn drop_counts(&mut self, current: &mut ActiveFrequency) {
        if let Some(counted) = current.counted.take() {
            let _ = self.tasks.submit(DROP, move |_| {
                drop(counted);
                TaskOutcome::Cancelled
            });
        }
    }
}

/// The Events chart. There is one, shown above the log or hidden.
impl Workbench {
    /// Shows the Events chart. One that was never counted is counted in
    /// [`poll`](Self::poll) once every source with a profile is open or has
    /// failed, if any source has one.
    pub fn show_frequency(&mut self) {
        self.counting.shown = true;
        self.counting
            .current
            .get_or_insert_with(ActiveFrequency::new);
        self.signal.updated();
    }

    /// Hides the Events chart. Its counts are kept for when it is shown
    /// again.
    pub fn hide_frequency(&mut self) {
        self.counting.shown = false;
        self.signal.updated();
    }

    /// Whether the Events chart is shown.
    pub fn is_frequency_shown(&self) -> bool {
        self.counting.shown
    }

    /// The Events chart, from the first time it was shown on.
    pub fn frequency(&self) -> Option<&ActiveFrequency> {
        self.counting.current.as_ref()
    }

    /// The same, to zoom, pan and select.
    pub fn frequency_mut(&mut self) -> Option<&mut ActiveFrequency> {
        self.counting.current.as_mut()
    }

    /// What the Events chart counts.
    pub fn frequency_choice(&self) -> &FrequencyChoice {
        &self.counting.choice
    }

    /// Keeps `choice` and counts again, if the chart was shown.
    pub fn set_frequency_choice(&mut self, choice: FrequencyChoice) {
        self.counting.choice = choice;
        self.count_now();
    }

    /// Counts with the sources and choices as they are now, in place of the
    /// counts that are there. A source that is not open yet is left out.
    pub fn count_now(&mut self) {
        if self.counting.current.is_none() {
            return;
        }
        let choice = self.counting.choice.clone();
        let request = CountRequest {
            sources: self.sources_to_read(),
            chosen: choice.sources,
            query: choice.query,
            range: choice.range,
            search: self.config.timeline.search,
            profiles: ProfileLimits::default(),
            regex: self.config.search.regex,
            buckets: AggregationLimits::default(),
            most_buckets: self.config.events_buckets.0,
            top_field: choice.top_field,
        };
        // Nothing more is taken from the old task, even if this one is
        // refused, nor from a "Go to" in its counts.
        self.counting.tasks.close_view(COUNT);
        self.going.forget();

        let Some(mut current) = self.counting.current.take() else {
            return;
        };
        self.counting.drop_counts(&mut current);
        current.freshness.clear();
        current.progress = Progress {
            completed: 0,
            total: None,
        };
        let submitted = self.counting.tasks.submit(COUNT, move |context| {
            let answer = count(request, context.cancellation_token(), |progress| {
                context.report_progress(progress);
            });
            TaskOutcome::Completed(answer)
        });
        current.stage = match submitted {
            Ok(_) => FrequencyStage::Counting,
            Err(error) => FrequencyStage::Failed(error.to_string()),
        };
        self.counting.current = Some(current);
        self.signal.updated();
    }

    /// Stops counting. Nothing of it is kept, and it does not start again by
    /// itself.
    pub fn cancel_count(&mut self) {
        let current = self.counting.current.as_mut();
        if let Some(current) = current.filter(|one| one.stage == FrequencyStage::Counting) {
            current.stage = FrequencyStage::Cancelled;
            self.counting.tasks.close_view(COUNT);
            self.signal.updated();
        }
    }

    /// For tests: keeps the counting worker busy until the sender is
    /// dropped, so that a count waits in the queue and stays counting.
    #[cfg(test)]
    pub(crate) fn hold_count_worker(&mut self) -> std::sync::mpsc::Sender<()> {
        /// A hit means that a test forgot to let the worker go on.
        const DEADLINE: std::time::Duration = std::time::Duration::from_secs(60);
        let tasks = &mut self.counting.tasks;
        let view = ViewId::from_raw(7);
        let (release, released) = std::sync::mpsc::channel::<()>();
        let (started, has_started) = std::sync::mpsc::channel::<()>();
        let submitted = tasks.submit(view, move |_| {
            let _ = started.send(());
            let _ = released.recv_timeout(DEADLINE);
            TaskOutcome::Cancelled
        });
        if let Err(error) = submitted {
            panic!("{error}");
        }
        if let Err(error) = has_started.recv_timeout(DEADLINE) {
            panic!("the worker never started: {error}");
        }
        tasks.close_view(view);
        release
    }

    /// Takes over what the task found, counts a chart that is shown and was
    /// never counted, and says how the sources changed.
    pub(super) fn poll_frequency(&mut self) {
        for _ in 0..WAITING_ANSWERS {
            let Some(update) = self.counting.tasks.try_next_update() else {
                break;
            };
            self.take_count(update);
        }
        if self.is_count_due() {
            self.count_now();
        }
        self.note_changed_counted_sources();
    }

    fn take_count(&mut self, update: TaskUpdate<CountAnswer>) {
        let Some(current) = &mut self.counting.current else {
            return;
        };
        if update.view != COUNT {
            return;
        }
        current.stage = match update.kind {
            UpdateKind::Progress(progress) => {
                current.progress = progress;
                return;
            }
            UpdateKind::Finished(TaskOutcome::Completed(answer)) => match answer {
                Ok(Some(counted)) => {
                    current.take(counted);
                    return;
                }
                Ok(None) => FrequencyStage::Cancelled,
                Err(why) => FrequencyStage::Failed(why),
            },
            UpdateKind::Finished(TaskOutcome::Panicked) => FrequencyStage::Failed(
                "Logsy failed while it counted the events; the console has the details".to_owned(),
            ),
            UpdateKind::Finished(TaskOutcome::Cancelled) => FrequencyStage::Cancelled,
            UpdateKind::Partial(_) => return,
        };
    }

    /// Whether a chart that was never counted is shown and can be counted.
    fn is_count_due(&self) -> bool {
        let waits = self
            .counting
            .current
            .as_ref()
            .is_some_and(|current| current.stage == FrequencyStage::Waiting);
        self.counting.shown && waits && self.are_chosen_sources_ready()
    }

    fn note_changed_counted_sources(&mut self) {
        let Some(current) = &mut self.counting.current else {
            return;
        };
        let Some(counted) = &current.counted else {
            return;
        };
        for read in &counted.read {
            let (freshness, _) = read.freshness(&self.session, &self.sources);
            current.freshness.insert(read.source, freshness);
        }
    }
}
