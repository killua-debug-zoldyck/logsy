//! The timeline of the timeline tab: building it and filtering it. Its
//! threads are its own, so that building holds up neither scrolling nor
//! searching.

use std::sync::Arc;

use logsy_parser::{ProfileLimits, TimeRange};

use crate::timeline::{BuildRequest, Built, RowTexts, build};
use crate::{
    ActiveTimeline, Orchestrator, OrchestratorConfig, OrchestratorError, Progress, SearchInput,
    SessionError, TabContent, TabId, TaskOutcome, TaskUpdate, TextChange, TimelineFilterChange,
    TimelineStage, TimelineTab, UpdateKind, UpdateSignal, ViewId, Workbench,
};

/// Two, so that the texts of the rows seldom wait for a build. Either takes
/// any task: a build that was replaced and still runs can hold one while the
/// new one holds the other, and then texts wait. So do they while reads on a
/// share that does not answer hold both.
const WORKERS: usize = 2;
/// Requests that can wait: one that replaces one that still ends, and the
/// same for texts.
const WAITING_TASKS: usize = 4;
/// Answers that can wait.
const WAITING_ANSWERS: usize = 8;

const BUILD: ViewId = ViewId::from_raw(0);
pub(super) const TEXTS: ViewId = ViewId::from_raw(1);

/// What a task of the timeline answers with.
pub(super) enum TimelineAnswer {
    /// The text filter that was compiled, before the sources are read.
    Filter(String),
    Built(Box<Built>),
    Texts(RowTexts),
}

/// The timeline and its threads.
pub(super) struct Timelining {
    pub(super) tasks: Orchestrator<TimelineAnswer>,
    pub(super) current: Option<ActiveTimeline>,
    /// A text filter that is not compiled yet.
    pattern: Option<SearchInput>,
}

impl Timelining {
    pub(super) fn start(signal: Arc<UpdateSignal>) -> Result<Self, OrchestratorError> {
        let config = OrchestratorConfig::new(WORKERS, WAITING_TASKS, WAITING_ANSWERS)?;
        Ok(Self {
            tasks: Orchestrator::start_waking(config, signal)?,
            current: None,
            pattern: None,
        })
    }

    pub(super) fn shutdown(self) {
        self.tasks.shutdown();
    }

    /// Drops the timeline and cancels its tasks.
    pub(super) fn forget(&mut self) {
        self.tasks.close_view(BUILD);
        self.tasks.close_view(TEXTS);
        self.current = None;
        self.pattern = None;
    }
}

/// The timeline. There is at most one built timeline at a time.
impl Workbench {
    /// Shows the timeline tab, after adding one if there is none
    /// ([`Session::open_timeline`](crate::Session::open_timeline)). It is built
    /// in [`poll`](Self::poll) once every source with a profile is open or has
    /// failed, if any source has one.
    ///
    /// # Errors
    ///
    /// As [`Session::open_timeline`](crate::Session::open_timeline).
    pub fn open_timeline(&mut self) -> Result<TabId, SessionError> {
        let tab = self.session.open_timeline()?;
        self.follow_timeline_tab();
        Ok(tab)
    }

    /// The timeline of the timeline tab that was shown last.
    pub fn timeline(&self) -> Option<&ActiveTimeline> {
        self.timelining.current.as_ref()
    }

    /// Builds the timeline with the sources and choices as they are now, in
    /// place of the one that is there. A source that is not open yet is left
    /// out.
    pub fn build_timeline_now(&mut self) {
        let Some(tab) = self.timelining.current.as_ref().map(|current| current.tab) else {
            return;
        };
        let Some(filter) = self.timeline_tab(tab).cloned() else {
            return;
        };
        let request = BuildRequest {
            sources: self.sources_to_read(),
            filter,
            pattern: self.timelining.pattern.clone(),
            config: self.config.timeline,
            profiles: ProfileLimits::default(),
            regex: self.config.search.regex,
        };
        let Some(current) = &mut self.timelining.current else {
            return;
        };
        // The old timeline is dropped before the next one is read, and nothing
        // more is taken from the task before, even if this one is refused.
        self.timelining.tasks.close_view(BUILD);
        current.built = None;
        current.freshness.clear();
        current.moment = None;
        // Of the old rows.
        current.texts = Default::default();
        self.timelining.tasks.close_view(TEXTS);
        current.progress = Progress {
            completed: 0,
            total: None,
        };
        let submitted = self.timelining.tasks.submit(BUILD, move |context| {
            let built = build(
                request,
                context.cancellation_token(),
                |text| context.send_partial(TimelineAnswer::Filter(text)),
                |progress| context.report_progress(progress),
            );
            TaskOutcome::Completed(TimelineAnswer::Built(Box::new(built)))
        });
        current.stage = match submitted {
            Ok(_) => TimelineStage::Building,
            Err(error) => TimelineStage::Failed(error.to_string()),
        };
        self.signal.updated();
    }

    /// Stops building. Nothing of it is kept, and it does not start again by
    /// itself.
    pub fn cancel_timeline(&mut self) {
        let current = self.timelining.current.as_mut();
        if let Some(current) = current.filter(|one| one.stage == TimelineStage::Building) {
            current.stage = TimelineStage::Cancelled;
            self.timelining.tasks.close_view(BUILD);
            self.signal.updated();
        }
    }

    /// Keeps the filters in the timeline tab and builds the timeline again. A
    /// new text is kept once its task has compiled it.
    pub fn set_timeline_filter(&mut self, change: TimelineFilterChange) {
        let Some(tab) = self.timelining.current.as_ref().map(|current| current.tab) else {
            return;
        };
        let Some(filter) = self.session.timeline_tab_mut(tab) else {
            return;
        };
        filter.sources = change.sources;
        filter.time = change.time;
        filter.severity = change.severity;
        match change.text {
            TextChange::Keep => {}
            TextChange::Set(input) if !input.text.is_empty() => {
                self.timelining.pattern = Some(input);
            }
            TextChange::Clear | TextChange::Set(_) => {
                filter.text = None;
                self.timelining.pattern = None;
            }
        }
        self.build_timeline_now();
    }

    /// Shows the timeline tab, after adding one if there is none, with only
    /// the events of `time`, such as a stretch of a chart, and builds it
    /// again. Its other filters stay.
    ///
    /// # Errors
    ///
    /// As [`Session::open_timeline`](crate::Session::open_timeline).
    pub fn filter_timeline_by_time(&mut self, time: TimeRange) -> Result<TabId, SessionError> {
        let tab = self.open_timeline()?;
        if let Some(filter) = self.session.timeline_tab_mut(tab) {
            filter.time = Some(time);
            self.build_timeline_now();
        }
        Ok(tab)
    }

    /// Takes over what the task found, follows the tab that is shown, and
    /// says how the sources changed.
    pub(super) fn poll_timeline(&mut self) {
        for _ in 0..WAITING_ANSWERS {
            let Some(update) = self.timelining.tasks.try_next_update() else {
                break;
            };
            self.take_timeline_answer(update);
        }
        self.follow_timeline_tab();
        if self.is_timeline_due() {
            self.build_timeline_now();
        }
        self.note_changed_sources();
    }

    fn take_timeline_answer(&mut self, update: TaskUpdate<TimelineAnswer>) {
        let Some(current) = &mut self.timelining.current else {
            return;
        };
        if update.view == TEXTS {
            match update.kind {
                UpdateKind::Finished(TaskOutcome::Completed(TimelineAnswer::Texts(texts))) => {
                    current.texts.take(texts);
                }
                UpdateKind::Finished(_) => current.texts.take(Vec::new()),
                UpdateKind::Partial(_) | UpdateKind::Progress(_) => {}
            }
            return;
        }
        current.stage = match update.kind {
            UpdateKind::Progress(progress) => {
                current.progress = progress;
                return;
            }
            UpdateKind::Partial(TimelineAnswer::Filter(text)) => {
                if let Some(filter) = self.session.timeline_tab_mut(current.tab) {
                    filter.text = Some(text);
                    self.timelining.pattern = None;
                }
                return;
            }
            UpdateKind::Finished(TaskOutcome::Completed(TimelineAnswer::Built(built))) => {
                match *built {
                    Ok(Some(built)) => {
                        current.built = Some(built);
                        current.builds += 1;
                        TimelineStage::Built
                    }
                    Ok(None) => TimelineStage::Cancelled,
                    Err(why) => TimelineStage::Failed(why),
                }
            }
            UpdateKind::Finished(TaskOutcome::Panicked) => TimelineStage::Failed(
                "Logsy failed while it built the timeline; the console has the details".to_owned(),
            ),
            UpdateKind::Finished(TaskOutcome::Cancelled) => TimelineStage::Cancelled,
            UpdateKind::Partial(TimelineAnswer::Built(_) | TimelineAnswer::Texts(_))
            | UpdateKind::Finished(TaskOutcome::Completed(
                TimelineAnswer::Filter(_) | TimelineAnswer::Texts(_),
            )) => return,
        };
    }

    /// Keeps a timeline for the tab that is shown, if it is one, and drops
    /// that of a tab that was closed.
    fn follow_timeline_tab(&mut self) {
        let current = self.timelining.current.as_ref().map(|current| current.tab);
        if current.is_some_and(|tab| self.session.tab(tab).is_none()) {
            self.timelining.forget();
        }
        let Some(active) = self.session.active() else {
            return;
        };
        if self.timeline_tab(active).is_some() && current != Some(active) {
            self.timelining.forget();
            self.timelining.current = Some(ActiveTimeline::new(active));
        }
    }

    /// Whether a timeline that was never built is shown and can be built.
    fn is_timeline_due(&self) -> bool {
        let is_shown = self.timelining.current.as_ref().is_some_and(|current| {
            current.stage == TimelineStage::Waiting && self.session.active() == Some(current.tab)
        });
        is_shown && self.are_chosen_sources_ready()
    }

    fn timeline_tab(&self, tab: TabId) -> Option<&TimelineTab> {
        match self.session.tab(tab)?.content() {
            TabContent::Timeline(timeline) => Some(timeline),
            TabContent::Source(_) | TabContent::Metrics(_) => None,
        }
    }

    fn note_changed_sources(&mut self) {
        let Some(current) = &mut self.timelining.current else {
            return;
        };
        let Some(built) = &current.built else {
            return;
        };
        for read in &built.read {
            let (freshness, is_open) = read.freshness(&self.session, &self.sources);
            current.freshness.insert(read.source, freshness);
            if let Some(moment) = &mut current.moment {
                moment.note(read.source, freshness, is_open);
            }
        }
    }
}
