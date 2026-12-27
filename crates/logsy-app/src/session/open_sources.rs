use std::collections::VecDeque;
use std::num::NonZeroUsize;
use std::path::Path;
use std::sync::Arc;

use logsy_io::{EncodingChoice, ReadLimits};
use logsy_model::SourceId;
use logsy_platform::WalkOptions;
use logsy_workspace::SavedSourceView;

use super::closed_tabs::ClosedTabs;
use super::file_job;
use super::file_jobs::{FileJobs, Runner};
use super::session_source::{Origin, SessionSource};
use super::waiting_jobs::Waiting;
use crate::{
    Bookmarks, FolderReport, Progress, SessionConfig, SessionError, SessionHistory, SourceStage,
    SourceState, SourceTab, Tab, TabContent, TabId, TabLimit, UpdateSignal,
};
use crate::{ReadingChoice, ReadingChoiceError};

/// Everything that is open: the sources, their tabs in order, and the active
/// tab.
///
/// Its methods return at once. Files are opened and recognised by tasks on
/// threads of their own; [`poll`](Self::poll) takes over what they found.
///
/// - **A source has at least one tab.** Closing its last tab closes it, so
///   there is never an open file that the user cannot see.
/// - **A path is open once.** Opening it again shows the tab it has. A second
///   tab on one source is made with [`another_tab`](Self::another_tab).
/// - **A source keeps its identity.** A path that was open before in this
///   session gets its old [`SourceId`] back, and with it its bookmarks; its
///   generation says whether the file is still the same.
/// - **Sources are independent.** One that does not answer holds up neither
///   this type nor the others, except that one drive or share opens only a few
///   files at a time.
pub struct Session {
    pub(super) jobs: FileJobs,
    pub(super) waiting: VecDeque<(SourceId, Waiting)>,
    pub(super) sources: Vec<SessionSource>,
    pub(super) tabs: Vec<Tab>,
    pub(super) active: Option<TabId>,
    pub(super) closed: ClosedTabs,
    pub(super) history: SessionHistory,
    pub(super) bookmarks: Bookmarks,
    pub(super) folder_reports: Vec<FolderReport>,
    pub(super) limit: TabLimit,
    folder_files: Option<NonZeroUsize>,
    pub(super) reads: ReadLimits,
    signal: Arc<UpdateSignal>,
    last_source: u64,
    last_tab: u64,
}

/// Answers taken over by one [`Session::poll`], so that many files opened at
/// once cannot hold up a frame.
const ANSWERS_PER_POLL: usize = 64;

impl Session {
    /// An empty session. `signal` is told whenever [`poll`](Self::poll) has
    /// something to take over.
    ///
    /// # Errors
    ///
    /// Returns [`SessionError::Workers`] if a thread cannot be started.
    pub fn start(config: SessionConfig, signal: Arc<UpdateSignal>) -> Result<Self, SessionError> {
        Self::with_runner(config, signal, Arc::new(file_job::run))
    }

    pub(super) fn with_runner(
        config: SessionConfig,
        signal: Arc<UpdateSignal>,
        runner: Arc<Runner>,
    ) -> Result<Self, SessionError> {
        let jobs = FileJobs::start(config.workers, Arc::clone(&signal), runner)
            .map_err(SessionError::Workers)?;
        Ok(Self {
            jobs,
            waiting: VecDeque::new(),
            sources: Vec::new(),
            tabs: Vec::new(),
            active: None,
            closed: ClosedTabs::new(config.tabs.get()),
            history: SessionHistory::default(),
            bookmarks: Bookmarks::new(config.bookmarks),
            folder_reports: Vec::new(),
            limit: config.tabs,
            folder_files: config.folder_files,
            reads: config.reads,
            signal,
            last_source: 0,
            last_tab: 0,
        })
    }

    /// Opens `path`, a file or a folder, in a new tab at the end, and shows
    /// that tab. If the path is open already, shows the tab it has; if opening
    /// it failed before, tries again.
    ///
    /// A folder's files replace its tab when they are open
    /// ([`FolderReport`]). A relative path starts at the current folder of the
    /// program. Nothing is read here.
    ///
    /// # Errors
    ///
    /// Returns [`SessionError::TooManyTabs`] at the limit and
    /// [`SessionError::InvalidPath`] for an empty path.
    pub fn open(&mut self, path: &Path) -> Result<TabId, SessionError> {
        self.open_with(path, None)
    }

    fn open_with(&mut self, path: &Path, walk: Option<WalkOptions>) -> Result<TabId, SessionError> {
        let path = std::path::absolute(path).map_err(|error| SessionError::InvalidPath {
            path: path.to_owned(),
            reason: error.to_string(),
        })?;
        if let Some(tab) = self.tab_of_path(&path) {
            self.active = Some(tab);
            self.choose_files(tab, walk);
            self.retry(tab);
            return Ok(tab);
        }
        self.check_room(1)?;
        let (id, choice, origin) = match self.closed_source_at(&path) {
            Some((id, choice)) => (id, choice, Origin::History),
            None => (self.new_source_id(), EncodingChoice::Detect, Origin::New),
        };
        let mut source = SessionSource::opening(id, path, choice, origin);
        source.walk = walk;
        let tab = self.add_source(source, self.tabs.len(), SavedSourceView::default());
        self.active = Some(tab);
        self.start_waiting();
        Ok(tab)
    }

    /// Opens the files of `folder` that `options` selects, as
    /// [`open`](Self::open) does for a folder with the default options. If the
    /// folder has a tab because opening it failed, tries again with these
    /// options.
    ///
    /// Closing its tab while it is being opened cancels it: none of its files
    /// is opened then, and those that were open before stay.
    ///
    /// # Errors
    ///
    /// As [`open`](Self::open). That `folder` is no folder is found by the
    /// task, and is then the reason of its tab.
    pub fn open_folder(
        &mut self,
        folder: &Path,
        options: WalkOptions,
    ) -> Result<TabId, SessionError> {
        let tab = self.open_with(folder, Some(options))?;
        Ok(tab)
    }

    /// Tries to open the source of `tab` again, if it failed.
    pub fn retry(&mut self, tab: TabId) {
        let Some(id) = self.tab(tab).and_then(Tab::source) else {
            return;
        };
        let Some(source) = self.sources.iter_mut().find(|source| source.id == id) else {
            return;
        };
        if matches!(source.stage, SourceStage::Failed { .. }) {
            source.stage = SourceStage::Opening;
            self.waiting.push_back((id, Waiting::Open));
            self.start_waiting();
        }
    }

    /// Takes over new options for a folder that was not opened.
    fn choose_files(&mut self, tab: TabId, walk: Option<WalkOptions>) {
        let id = self.tab(tab).and_then(Tab::source);
        let source = self.sources.iter_mut().find(|source| Some(source.id) == id);
        if let Some(source) = source
            && matches!(source.stage, SourceStage::Failed { .. })
        {
            source.walk = walk;
        }
    }

    /// Opens another tab beside `tab` that shows the same, and shows it.
    /// From then on each has its own place.
    ///
    /// # Errors
    ///
    /// Returns [`SessionError::TooManyTabs`] at the limit. `Ok(None)` if there
    /// is no such tab.
    pub fn another_tab(&mut self, tab: TabId) -> Result<Option<TabId>, SessionError> {
        let Some(index) = self.index_of(tab) else {
            return Ok(None);
        };
        self.check_room(1)?;
        let content = self.tabs[index].content.clone();
        let id = self.insert_tab(index + 1, content);
        self.active = Some(id);
        Ok(Some(id))
    }

    /// Keeps how the user chose to read `source` in time order. A source that
    /// is not open in any tab is left alone.
    ///
    /// # Errors
    ///
    /// Returns a [`ReadingChoiceError`] for a choice that a saved
    /// investigation could not hold; the one before stays then.
    pub fn set_reading(
        &mut self,
        source: SourceId,
        choice: ReadingChoice,
    ) -> Result<(), ReadingChoiceError> {
        choice.check()?;
        if let Some(source) = self.sources.iter_mut().find(|open| open.id == source) {
            source.reading = choice;
        }
        Ok(())
    }

    /// Shows `tab`.
    pub fn activate(&mut self, tab: TabId) {
        if self.index_of(tab).is_some() {
            self.active = Some(tab);
        }
    }

    /// Moves `tab` so that it is at `index`, or at the end.
    pub fn move_tab(&mut self, tab: TabId, index: usize) {
        if let Some(from) = self.index_of(tab) {
            let tab = self.tabs.remove(from);
            self.tabs.insert(index.min(self.tabs.len()), tab);
        }
    }

    /// Takes over what the tasks found, and starts the next ones. Call it in
    /// every frame. Returns whether anything changed.
    pub fn poll(&mut self) -> bool {
        for taken in 0..ANSWERS_PER_POLL {
            let Some((source, answer)) = self.jobs.next_answer() else {
                // An abandoned job may have ended, which makes room too.
                self.start_waiting();
                return taken > 0;
            };
            self.take_answer(source, answer);
            self.start_waiting();
        }
        self.signal.updated();
        true
    }

    /// The tabs, from the first.
    pub fn tabs(&self) -> &[Tab] {
        &self.tabs
    }

    /// The tab.
    pub fn tab(&self, tab: TabId) -> Option<&Tab> {
        self.tabs.iter().find(|open| open.id == tab)
    }

    /// What a tab of raw lines shows, to change it.
    pub fn source_tab_mut(&mut self, tab: TabId) -> Option<&mut SourceTab> {
        let tab = self.tabs.iter_mut().find(|open| open.id == tab)?;
        match &mut tab.content {
            TabContent::Source(tab) => Some(tab),
            TabContent::Timeline(_) | TabContent::Metrics(_) => None,
        }
    }

    /// The tab that is shown; `None` only without tabs.
    pub fn active(&self) -> Option<TabId> {
        self.active
    }

    /// Every source with a tab, in the order they were opened.
    pub fn sources(&self) -> &[SessionSource] {
        &self.sources
    }

    /// The source.
    pub fn source(&self, source: SourceId) -> Option<&SessionSource> {
        self.sources.iter().find(|open| open.id == source)
    }

    /// Whether [`reopen_closed`](Self::reopen_closed) has a tab to bring back.
    pub fn can_reopen(&self) -> bool {
        !self.closed.is_empty()
    }

    /// Every source of this session, closed ones included.
    pub fn history(&self) -> &SessionHistory {
        &self.history
    }

    /// The bookmarks. Those of a closed source are kept, for when it is
    /// opened again.
    pub fn bookmarks(&self) -> &Bookmarks {
        &self.bookmarks
    }

    /// The bookmarks, to change them.
    pub fn bookmarks_mut(&mut self) -> &mut Bookmarks {
        &mut self.bookmarks
    }

    /// The most tabs that can be open.
    pub fn tab_limit(&self) -> TabLimit {
        self.limit
    }

    /// The most files a folder opens unless the user enters another number:
    /// [`SessionConfig::folder_files`], or else the tab limit, since more
    /// could not be open anyway.
    pub fn folder_file_limit(&self) -> usize {
        self.folder_files
            .map_or(self.limit.get(), NonZeroUsize::get)
    }

    /// How far opening `source` is, if it is a folder: the files found so far,
    /// and once all are found, how many of them were opened or tried.
    pub fn opening_progress(&self, source: SourceId) -> Option<Progress> {
        self.jobs.progress(source)
    }

    /// What happened to the folders opened since the last call.
    pub fn take_folder_reports(&mut self) -> Vec<FolderReport> {
        std::mem::take(&mut self.folder_reports)
    }

    /// Cancels every task and joins the threads. It takes as long as the
    /// longest read that runs: Windows cannot interrupt one on a share that
    /// went away.
    pub fn shutdown(self) {
        self.jobs.shutdown();
    }

    // Shared by the modules beside this one.

    /// Records that `source` could not be opened.
    pub(super) fn fail(&mut self, source: SourceId, reason: String) {
        if let Some(source) = self.sources.iter_mut().find(|open| open.id == source) {
            source.stage = SourceStage::Failed { reason };
        }
    }

    /// Adds `source` with one tab at `index` and opens it when there is room.
    pub(super) fn add_source(
        &mut self,
        source: SessionSource,
        index: usize,
        view: SavedSourceView,
    ) -> TabId {
        let id = source.id;
        self.sources.push(source);
        self.waiting.push_back((id, Waiting::Open));
        self.insert_tab(index, TabContent::Source(SourceTab::pending(id, view)))
    }

    pub(super) fn insert_tab(&mut self, index: usize, content: TabContent) -> TabId {
        self.last_tab += 1;
        let id = TabId::from_raw(self.last_tab);
        self.tabs.insert(index, Tab { id, content });
        id
    }

    pub(super) fn new_source_id(&mut self) -> SourceId {
        self.last_source += 1;
        SourceId::from_raw(self.last_source)
    }

    pub(super) fn check_room(&self, more: usize) -> Result<(), SessionError> {
        let max = self.limit.get();
        if self.tabs.len().saturating_add(more) > max {
            Err(SessionError::TooManyTabs { max })
        } else {
            Ok(())
        }
    }

    /// The first tab that shows the file at `path`.
    pub(super) fn tab_of_path(&self, path: &Path) -> Option<TabId> {
        let shows = |tab: &&Tab| {
            tab.source()
                .and_then(|source| self.source(source))
                .is_some_and(|source| is_same_path(&source.path, path))
        };
        self.tabs.iter().find(shows).map(Tab::id)
    }

    /// A source of this session that was closed and had `path`.
    fn closed_source_at(&self, path: &Path) -> Option<(SourceId, EncodingChoice)> {
        self.history
            .iter()
            .find(|entry| entry.state != SourceState::Open && is_same_path(&entry.path, path))
            .map(|entry| (entry.source, entry.choice))
    }

    pub(super) fn index_of(&self, tab: TabId) -> Option<usize> {
        self.tabs.iter().position(|open| open.id == tab)
    }
}

/// Whether two full paths are the same text but for ASCII letter case, as
/// for the recent files. Two names of one file, as through a link, are two
/// sources.
fn is_same_path(a: &Path, b: &Path) -> bool {
    a.as_os_str().eq_ignore_ascii_case(b.as_os_str())
}
