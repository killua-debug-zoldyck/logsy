//! "Go to" from the Events chart: finding, in a task, the first event of the
//! chosen stretch in the file of the tab that is shown, and going to it.
//! Choosing buckets reads nothing; only this does, once asked.

use std::ops::Range;
use std::sync::Arc;

use logsy_analytics::{FirstEvent, FrozenSources, SourceChange, first_event};
use logsy_model::CancellationToken;
use logsy_parser::{ProfileLimits, SearchConfig, TimeRange};

use super::event_jump::{JumpFrom, JumpNotice};
use crate::source_reading::{SourceToRead, read_sources, timed};
use crate::{
    Orchestrator, OrchestratorConfig, OrchestratorError, TabId, TaskOutcome, TaskUpdate,
    UpdateKind, UpdateSignal, ViewId, Workbench,
};

/// One: a search reads one file up to the event, and the next one replaces
/// it.
const WORKERS: usize = 1;
/// A search that replaces one that still ends.
const WAITING_TASKS: usize = 2;
/// Answers that can wait.
const WAITING_ANSWERS: usize = 4;

const GO: ViewId = ViewId::from_raw(0);

/// What a search answers with: the event, or why it could not look.
type GoAnswer = Result<FirstEvent, String>;

/// Everything a search needs, so that it can run on a worker.
struct GoRequest {
    /// The file of the shown tab as the chart froze it.
    frozen: FrozenSources,
    /// The same file as it is open now, with the chart's choice of profile
    /// and zone; none if it is not open.
    sources: Vec<SourceToRead>,
    time: TimeRange,
    search: SearchConfig,
}

impl GoRequest {
    fn run(self, cancel: &CancellationToken) -> TaskOutcome<GoAnswer> {
        let Some((readable, _)) = read_sources(self.sources, &ProfileLimits::default(), cancel)
        else {
            return TaskOutcome::Cancelled;
        };
        let Some(one) = readable.first() else {
            return TaskOutcome::Completed(Ok(FirstEvent::Changed(SourceChange::Closed)));
        };
        let found = first_event(&self.frozen, &timed(one), self.time, &self.search, cancel);
        TaskOutcome::Completed(found.map_err(|error| error.to_string()))
    }
}

/// The search for the event to go to, and its thread.
pub(super) struct Going {
    tasks: Orchestrator<GoAnswer>,
    /// The tab the search was asked in and the count it was asked of. An
    /// answer for another tab or count is dropped.
    asked: Option<(TabId, u64)>,
}

impl Going {
    pub(super) fn start(signal: Arc<UpdateSignal>) -> Result<Self, OrchestratorError> {
        let config = OrchestratorConfig::new(WORKERS, WAITING_TASKS, WAITING_ANSWERS)?;
        Ok(Self {
            tasks: Orchestrator::start_waking(config, signal)?,
            asked: None,
        })
    }

    /// Stops the search, whose answer is of a chart that is gone.
    pub(super) fn forget(&mut self) {
        self.tasks.close_view(GO);
        self.asked = None;
    }

    pub(super) fn shutdown(self) {
        self.tasks.shutdown();
    }
}

impl Workbench {
    /// Finds, in a task, the first event in file order of the Events chart's
    /// `buckets` in the file of the tab that is shown, and goes to its line
    /// there. [`take_jump_notice`](Self::take_jump_notice) says why if that
    /// cannot be done: no file is shown, it is not in the chart, it has no
    /// event in the stretch, or it was replaced since the count. A search
    /// that is still going is replaced.
    pub fn go_to_first_event(&mut self, buckets: Range<usize>) {
        self.going.tasks.close_view(GO);
        self.going.asked = None;
        let asked = self.first_event_request(buckets);
        let (tab, revision, request) = match asked {
            Ok(asked) => asked,
            Err(notice) => {
                self.jumping.notice = Some(notice);
                self.signal.updated();
                return;
            }
        };
        let task =
            move |context: &crate::TaskContext<GoAnswer>| request.run(context.cancellation_token());
        match self.going.tasks.submit(GO, task) {
            Ok(_) => self.going.asked = Some((tab, revision)),
            Err(error) => self.jumping.notice = Some(JumpNotice::Unreadable(error.to_string())),
        }
        self.signal.updated();
    }

    /// Whether "Go to" is looking for its event.
    pub fn is_going_to_first_event(&self) -> bool {
        self.going.asked.is_some()
    }

    /// What the search needs, with the tab and the count it is for.
    fn first_event_request(
        &self,
        buckets: Range<usize>,
    ) -> Result<(TabId, u64, GoRequest), JumpNotice> {
        let tab = self.session.active().ok_or(JumpNotice::NoFileShown)?;
        let source = self
            .session
            .tab(tab)
            .and_then(crate::Tab::source)
            .ok_or(JumpNotice::NoFileShown)?;
        let active = self.counting.current.as_ref();
        let counted = active.and_then(|active| Some((active, active.counted.as_ref()?)));
        let (active, counted) = counted.ok_or(JumpNotice::NotCounted)?;
        let time = active.time_range(buckets).ok_or(JumpNotice::NotCounted)?;
        let read = counted.read.iter().find(|read| read.source == source);
        let read = read.ok_or(JumpNotice::NotCounted)?;
        let frozen = counted.frozen.only(|one| one == source);
        let frozen = frozen.map_err(|error| JumpNotice::Unreadable(error.to_string()))?;
        let mut sources = self.sources_to_read();
        sources.retain(|one| one.source == source);
        for one in &mut sources {
            one.reading = read.reading.clone();
        }
        let request = GoRequest {
            frozen,
            sources,
            time,
            search: self.config.timeline.search,
        };
        Ok((tab, active.revision, request))
    }

    /// Takes over what the search found, unless the tab shown or the count
    /// changed since it was asked for.
    pub(super) fn poll_first_event(&mut self) {
        for _ in 0..WAITING_ANSWERS {
            let Some(update) = self.going.tasks.try_next_update() else {
                break;
            };
            self.take_first_event(update);
        }
    }

    fn take_first_event(&mut self, update: TaskUpdate<GoAnswer>) {
        let UpdateKind::Finished(outcome) = update.kind else {
            return;
        };
        let Some((tab, revision)) = self.going.asked.take() else {
            return;
        };
        let counted = self.counting.current.as_ref().map(|active| active.revision);
        if self.session.active() != Some(tab) || counted != Some(revision) {
            return;
        }
        let notice = match outcome {
            TaskOutcome::Completed(Ok(FirstEvent::Found(event))) => {
                self.go_to_event_in(event, JumpFrom::Chart, Some(tab));
                return;
            }
            TaskOutcome::Completed(Ok(FirstEvent::None)) => JumpNotice::NoEventThere,
            TaskOutcome::Completed(Ok(FirstEvent::Changed(_))) => JumpNotice::ChartStale,
            TaskOutcome::Completed(Ok(FirstEvent::Cancelled)) | TaskOutcome::Cancelled => return,
            TaskOutcome::Completed(Err(why)) => JumpNotice::Unreadable(why),
            TaskOutcome::Panicked => JumpNotice::Unreadable(
                "Logsy failed while it looked for the event; the console has the details"
                    .to_owned(),
            ),
        };
        self.jumping.notice = Some(notice);
        self.signal.updated();
    }
}
