use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use logsy_index::CheckpointInterval;
use logsy_io::{PollConfig, RetryPolicy};
use logsy_model::SourceId;
use logsy_parser::TimelineConfig;

use super::asking::Asked;
use super::bookmarking::Bookmarking;
use super::charting::Charting;
use super::counting::Counting;
use super::event_going::Going;
use super::event_jump::Jumping;
use super::evidence_exporting::EvidenceExporting;
use super::exporting::Exporting;
use super::listing::Listing;
use super::previewing::Previewing;
use super::profile_files::ProfileFiles;
use super::reading::Suggesting;
use super::searching::{self, SearchAnswer};
use super::task_answer::{TaskAnswer, TaskFor};
use super::timelining::Timelining;
use crate::{
    ActiveSearch, CopyLimit, Highlights, IndexedSource, LiveDriver, OpenView, Orchestrator,
    OrchestratorConfig, OrchestratorError, RowLimits, RowRequest, RowTop, RowView, SearchLimits,
    Session, SessionConfig, SessionError, SourceNow, TabId, TabPlace, TaskOutcome, UpdateKind,
    UpdateSignal, read_rows,
};

/// Limits of a [`Workbench`](crate::Workbench).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WorkbenchConfig {
    /// What is open.
    pub session: SessionConfig,
    /// The rows that each view keeps.
    pub rows: RowLimits,
    /// Lines between two entries of a line index.
    pub interval: CheckpointInterval,
    /// The threads that read for the views.
    pub workers: OrchestratorConfig,
    /// How often open files are looked at.
    pub poll: PollConfig,
    /// How an open file that cannot be read is tried again, and when Logsy
    /// stops trying until the user asks.
    pub retry: RetryPolicy,
    /// The most that one copy takes.
    pub copy: CopyLimit,
    /// Bounds of a search.
    pub search: SearchLimits,
    /// Bounds of a timeline.
    pub timeline: TimelineConfig,
    /// The most buckets of the Events chart.
    pub events_buckets: crate::EventsBuckets,
}

/// What the window shows: the open sources and tabs, kept up to date, and for
/// the tab that is shown its rows. Its methods return at once.
///
/// In every frame: [`poll`](Self::poll), then draw [`view`](Self::view), then
/// [`read_ahead`](Self::read_ahead), because drawing decides which rows are
/// needed.
///
/// Every open source is followed by the [`LiveDriver`]. Only the tab that is
/// shown reads and keeps rows.
pub struct Workbench {
    pub(super) workspace: super::workspace::State,
    pub(super) session: Session,
    pub(super) reads: Orchestrator<TaskAnswer>,
    pub(super) searches: Orchestrator<SearchAnswer>,
    driver: LiveDriver,
    pub(super) signal: Arc<UpdateSignal>,
    pub(super) config: WorkbenchConfig,
    /// What the driver follows.
    followed: BTreeSet<SourceId>,
    pub(super) sources: BTreeMap<SourceId, SourceNow>,
    pub(super) rows: BTreeMap<TabId, RowView>,
    problems: BTreeMap<SourceId, String>,
    shown: Option<TabId>,
    fault: Option<String>,
    pub(super) asked: Asked,
    pub(super) search: Option<ActiveSearch>,
    pub(super) highlights: Option<Highlights>,
    pub(super) highlighting: super::highlighting::State,
    pub(super) bookmarking: Bookmarking,
    pub(super) timelining: Timelining,
    pub(super) counting: Counting,
    pub(super) charting: Charting,
    pub(super) listing: Listing,
    pub(super) going: Going,
    pub(super) exporting: Exporting,
    pub(super) evidence: EvidenceExporting,
    pub(super) jumping: Jumping,
    pub(super) suggesting: Suggesting,
    pub(super) previewing: Previewing,
    pub(super) profile_files: ProfileFiles,
}

impl Workbench {
    /// An empty workbench. `signal` is told when there is something to draw.
    ///
    /// # Errors
    ///
    /// Returns [`SessionError::Workers`] if a thread cannot be started.
    pub fn start(config: WorkbenchConfig, signal: Arc<UpdateSignal>) -> Result<Self, SessionError> {
        let workers = |error| SessionError::Workers(OrchestratorError::WorkerSpawn(error));
        Ok(Self {
            workspace: Default::default(),
            session: Session::start(config.session, Arc::clone(&signal))?,
            reads: Orchestrator::start_waking(config.workers, Arc::clone(&signal))
                .map_err(SessionError::Workers)?,
            searches: searching::workers()
                .and_then(|config| Orchestrator::start_waking(config, Arc::clone(&signal)))
                .map_err(SessionError::Workers)?,
            timelining: Timelining::start(Arc::clone(&signal)).map_err(SessionError::Workers)?,
            counting: Counting::start(Arc::clone(&signal)).map_err(SessionError::Workers)?,
            charting: Charting::start(Arc::clone(&signal)).map_err(SessionError::Workers)?,
            listing: Listing::start(Arc::clone(&signal)).map_err(SessionError::Workers)?,
            going: Going::start(Arc::clone(&signal)).map_err(SessionError::Workers)?,
            exporting: Exporting::start(Arc::clone(&signal)).map_err(SessionError::Workers)?,
            evidence: EvidenceExporting::start(Arc::clone(&signal))
                .map_err(SessionError::Workers)?,
            jumping: Jumping::default(),
            suggesting: Suggesting::start(Arc::clone(&signal)).map_err(SessionError::Workers)?,
            previewing: Previewing::start(Arc::clone(&signal)).map_err(SessionError::Workers)?,
            profile_files: ProfileFiles::start(Arc::clone(&signal))
                .map_err(SessionError::Workers)?,
            driver: LiveDriver::start(config.poll, config.retry, Arc::clone(&signal))
                .map_err(workers)?,
            signal,
            config,
            followed: BTreeSet::new(),
            sources: BTreeMap::new(),
            rows: BTreeMap::new(),
            problems: BTreeMap::new(),
            shown: None,
            fault: None,
            asked: Asked::default(),
            search: None,
            highlights: None,
            highlighting: Default::default(),
            bookmarking: Bookmarking::default(),
        })
    }

    /// The sources and tabs.
    pub fn session(&self) -> &Session {
        &self.session
    }

    /// The sources and tabs, to open, close and move them.
    pub fn session_mut(&mut self) -> &mut Session {
        &mut self.session
    }

    /// What is known now of the open file of `source`: its length, how far
    /// it is indexed and its lines; `None` before its index starts.
    pub fn source_now(&self, source: SourceId) -> Option<&SourceNow> {
        self.sources.get(&source)
    }

    /// Why files are not followed any more, if so.
    pub fn fault(&self) -> Option<&str> {
        self.fault.as_deref()
    }

    /// Tries to read the source of `tab` again, if that failed.
    pub fn retry(&mut self, tab: TabId) {
        self.session.retry(tab);
        if let Some(source) = self.source_of(tab) {
            self.driver.retry(source);
        }
    }

    /// Takes over what the tasks and the driver found.
    pub fn poll(&mut self) {
        self.session.poll();
        self.take_rows();
        self.follow_open_sources();
        self.forget_closed();
        self.show_active();
        self.go_to_waiting_bookmark();
        self.poll_search();
        self.poll_suggestions();
        self.poll_timeline();
        self.poll_frequency();
        self.poll_metrics();
        self.poll_preview();
        self.poll_profile_files();
        self.poll_chart_records();
        self.poll_first_event();
        self.poll_chart_export();
        self.poll_evidence_export();
        self.go_to_waiting_event();
    }

    /// The tab that is shown, if its source is open.
    pub fn view(&mut self) -> Option<OpenView<'_>> {
        let tab = self.shown?;
        let rows = self.rows.get_mut(&tab)?;
        let (shown, source, bookmarks) = self.session.tab_with_source(tab)?;
        let TabPlace::Ready { follow, selection } = shown.place_mut() else {
            return None;
        };
        let now = self.sources.get(&source.id())?;
        let problem = self.problems.get(&source.id()).or(now.problem.as_ref());
        Some(OpenView {
            tab,
            source,
            now,
            rows,
            follow,
            selection,
            bookmarks,
            search: self.search.as_mut().filter(|search| {
                search.source() == source.id() && search.generation() == now.index.generation()
            }),
            problem: problem.map(String::as_str),
            highlights: self.highlights.as_mut(),
        })
    }

    /// Starts reading what the tab that is shown needs next.
    pub fn read_ahead(&mut self) {
        let Some(tab) = self.shown else {
            return;
        };
        let now = self
            .source_of(tab)
            .and_then(|source| Some((source, self.sources.get(&source)?.clone())));
        let (Some(rows), Some((source, now))) = (self.rows.get_mut(&tab), now) else {
            return;
        };
        let Some(request) = rows.next_request() else {
            return;
        };
        let submitted = self
            .reads
            .submit(TaskFor::Rows(tab).view(), move |context| {
                let indexed = IndexedSource {
                    source,
                    generation: request.generation,
                    index: &now.index,
                    reader: &now.reader,
                };
                let cancel = context.cancellation_token();
                let answer = read_rows(&indexed, &request, cancel, |part| {
                    context.send_partial(TaskAnswer::SomeRows(part));
                });
                let answer = answer.map_err(|error| error.to_string());
                TaskOutcome::Completed(TaskAnswer::Rows(request, answer))
            });
        match submitted {
            Ok(_) => {}
            // Every thread is busy and the queue is full: ask again.
            Err(OrchestratorError::QueueFull) => {
                rows.not_started(&request);
                self.signal.updated();
            }
            Err(error) => {
                rows.finished(&request, true);
                self.problems.insert(source, error.to_string());
            }
        }
    }

    /// Cancels every task and joins the threads, as [`Session::shutdown`] and
    /// [`LiveDriver::shutdown`] do. A read that Windows does not finish is
    /// waited for.
    pub fn shutdown(self) {
        self.timelining.shutdown();
        self.counting.shutdown();
        self.charting.shutdown();
        self.listing.shutdown();
        self.going.shutdown();
        self.exporting.shutdown();
        self.evidence.shutdown();
        self.suggesting.shutdown();
        self.previewing.shutdown();
        self.profile_files.shutdown();
        self.searches.shutdown();
        self.reads.shutdown();
        self.session.shutdown();
        self.driver.shutdown();
    }

    fn source_of(&self, tab: TabId) -> Option<SourceId> {
        self.session.tab(tab)?.source()
    }

    fn take_rows(&mut self) {
        let updates: Vec<_> = std::iter::from_fn(|| self.reads.try_next_update())
            .take(self.config.workers.update_queue_capacity())
            .collect();
        for update in updates {
            if update.view == TaskFor::Workspace.view() {
                self.workspace.receive(update.kind);
                continue;
            }
            if update.view == TaskFor::Highlights.view() {
                self.receive_highlights(update.kind);
                continue;
            }
            let Some(update) = self.take_asked(update) else {
                continue;
            };
            // Closed tabs have no rows any more, and their view is closed.
            let mut tabs = self.rows.keys().copied();
            let Some(tab) = tabs.find(|tab| TaskFor::Rows(*tab).view() == update.view) else {
                continue;
            };
            let source = self.source_of(tab);
            let Some(rows) = self.rows.get_mut(&tab) else {
                continue;
            };
            let problem = match update.kind {
                UpdateKind::Partial(TaskAnswer::SomeRows(part)) => {
                    rows.accept(part);
                    continue;
                }
                UpdateKind::Partial(TaskAnswer::Rows(request, answer))
                | UpdateKind::Finished(TaskOutcome::Completed(TaskAnswer::Rows(request, answer))) => {
                    take_answer(rows, &request, answer)
                }
                UpdateKind::Finished(TaskOutcome::Panicked) => {
                    rows.lost();
                    Some("Logsy failed while it read the file; the console has the details".into())
                }
                UpdateKind::Partial(_)
                | UpdateKind::Finished(TaskOutcome::Cancelled | TaskOutcome::Completed(_))
                | UpdateKind::Progress(_) => continue,
            };
            if let Some(source) = source {
                match problem {
                    Some(problem) => self.problems.insert(source, problem),
                    None => self.problems.remove(&source),
                };
            }
        }
    }

    /// Tells the driver what is open, and takes over its news.
    fn follow_open_sources(&mut self) {
        let open: BTreeSet<SourceId> = self
            .session
            .sources()
            .iter()
            .filter(|source| source.file().is_some())
            .map(|source| source.id())
            .collect();
        for closed in self.followed.difference(&open) {
            self.driver.remove(*closed);
        }
        for source in self.session.sources() {
            if open.contains(&source.id()) && !self.followed.contains(&source.id()) {
                self.driver.add(source, self.config.interval);
            }
        }
        self.followed = open;
        if let Err(stopped) = self.driver.pump() {
            self.fault = Some(stopped.to_string());
        }
        if let Some(news) = self.driver.news() {
            self.sources = news;
            for (source, now) in &self.sources {
                self.session.catch_up(*source, now);
            }
        }
    }

    /// Drops what belongs to closed tabs and sources.
    fn forget_closed(&mut self) {
        let (session, reads) = (&self.session, &mut self.reads);
        self.rows.retain(|tab, _| {
            let is_open = session.tab(*tab).is_some();
            if !is_open {
                reads.close_view(TaskFor::Rows(*tab).view());
            }
            is_open
        });
        let followed = &self.followed;
        self.sources.retain(|source, _| followed.contains(source));
        self.problems.retain(|source, _| followed.contains(source));
    }

    /// Makes the active tab the one that reads, and brings its rows up to
    /// date with its source.
    fn show_active(&mut self) {
        let active = self.session.active();
        if self.shown != active {
            if let Some(hidden) = self.shown.take() {
                self.reads.cancel(TaskFor::Rows(hidden).view());
                if let Some(rows) = self.rows.get_mut(&hidden) {
                    rows.release();
                }
            }
            self.shown = active;
            active.inspect(|tab| self.previewing.note_shown(*tab));
        }
        self.update_rows();
        if let Some(mut view) = self.view() {
            view.keep_up();
        }
    }

    fn update_rows(&mut self) -> Option<()> {
        let tab = self.shown?;
        let (shown, source, _) = self.session.tab_with_source(tab)?;
        let TabPlace::Ready { follow, .. } = shown.place_mut() else {
            return None;
        };
        let now = self.sources.get(&source.id())?;
        let generation = now.index.generation();
        let encoding = now.index.index(generation).ok()?.encoding();
        let limits = self.config.rows;
        let rows = self.rows.entry(tab).or_insert_with(|| {
            let mut rows = RowView::new(generation, encoding, now.source_len, limits);
            // A tab that comes back paused shows its old place, if the file
            // is still the one it was in.
            if let Some(anchor) = follow.anchor().filter(|anchor| anchor.stale.is_none()) {
                // At its line at once: if that cannot be read, the view
                // stays there and not at the start.
                rows.jump_to_line(RowTop {
                    offset: anchor.position.offset,
                    line: Some(anchor.position.line),
                });
            }
            rows
        });
        if rows.generation() != generation {
            rows.reset(generation, encoding, now.source_len);
        }
        rows.source_grew(now.source_len, now.indexed_bytes);
        Some(())
    }
}

/// Hands `answer` to `rows`. Returns why there are none, if reading failed.
fn take_answer(
    rows: &mut RowView,
    request: &RowRequest,
    answer: Result<Option<crate::RowAnswer>, String>,
) -> Option<String> {
    match answer {
        Ok(answer) => {
            if let Some(answer) = answer {
                rows.accept(answer);
            }
            rows.finished(request, false);
            None
        }
        Err(problem) => {
            rows.finished(request, true);
            Some(problem)
        }
    }
}
