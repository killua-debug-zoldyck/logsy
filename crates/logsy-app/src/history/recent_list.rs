use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use logsy_platform::{
    LoadedRecentFiles, MAX_RECENT_FILES_CEILING, OpenFailure, RecentFiles, RecentFilesError,
    RecentFilesLimit, RecentFilesOrigin, SavedRecentFiles, load_recent_files, save_recent_files,
};

use crate::{
    CheckOutcome, Orchestrator, OrchestratorConfig, OrchestratorError, RecentFileStatus,
    SessionHistory, SourceState, TaskOutcome, UpdateKind, UpdateSignal, ViewId, check_recent_files,
};

/// The stored list, read and written by one thread, so that one save never
/// overtakes another.
const DISK: ViewId = ViewId::from_raw(0);
/// Looking at the listed files. It has a thread of its own, because a dead
/// share can hold it up for minutes.
const CHECK: ViewId = ViewId::from_raw(1);

/// The files that were open before, for the list on screen: those of
/// [`RecentFiles`], which last longer than one session, and every other one of
/// this session.
///
/// It reads and writes the stored list by tasks, at the place it is given, and
/// looks at the listed files only when it is asked to
/// ([`check`](Self::check)). Its methods return at once, except
/// [`shutdown`](Self::shutdown).
pub struct RecentList {
    /// Where the list is stored; `None` keeps it in memory only.
    place: Option<PathBuf>,
    files: RecentFiles,
    stored: Stored,
    /// Changes made before the stored list was read, to repeat on it.
    early: Vec<Change>,
    /// Files of this session that the user removed from the list.
    hidden: BTreeSet<OsString>,
    /// What is known of the listed files since the last check.
    checked: BTreeMap<PathBuf, Option<OpenFailure>>,
    is_checking: bool,
    messages: Vec<String>,
    disk: Orchestrator<DiskAnswer>,
    checks: Orchestrator<RecentFileStatus>,
}

/// How the list in memory and the stored one compare.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stored {
    /// It is being read.
    Loading,
    /// They are the same, or the last attempt to store it failed.
    Same,
    /// It was changed since.
    Changed,
    /// A task writes it. `true` if it was changed again meanwhile.
    Saving(bool),
}

#[derive(Clone, Debug)]
enum Change {
    Used(PathBuf),
    Removed(PathBuf),
    Cleared,
}

enum DiskAnswer {
    Loaded(LoadedRecentFiles),
    Saved(Result<SavedRecentFiles, RecentFilesError>),
}

/// One file of the list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecentRow {
    /// Its full path.
    pub path: PathBuf,
    /// Whether it is open now, if it was opened in this session.
    pub is_open: Option<bool>,
    /// Whether it can be opened.
    pub check: RecentCheck,
}

/// What is known of a listed file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RecentCheck {
    /// Nobody looked.
    NotChecked,
    /// A task looks at it.
    Checking,
    /// It can be opened.
    Available,
    /// It cannot be opened now. It stays in the list.
    Unavailable(OpenFailure),
}

impl RecentList {
    /// Starts reading the list stored at `place`, at most 1 MiB. `signal` is
    /// told when there is something new to [`poll`](Self::poll).
    ///
    /// # Errors
    ///
    /// Returns [`OrchestratorError`] if a thread cannot be started.
    pub fn start(
        place: Option<PathBuf>,
        signal: Arc<UpdateSignal>,
    ) -> Result<Self, OrchestratorError> {
        let one_worker = |answers| OrchestratorConfig::new(1, 1, answers);
        let mut disk = Orchestrator::start_waking(one_worker(1)?, Arc::clone(&signal))?;
        let checks = Orchestrator::start_waking(one_worker(MAX_RECENT_FILES_CEILING)?, signal)?;
        let mut stored = Stored::Same;
        if let Some(place) = place.clone() {
            disk.submit(DISK, move |_| {
                let loaded = load_recent_files(&place, RecentFilesLimit::default());
                TaskOutcome::Completed(DiskAnswer::Loaded(loaded))
            })?;
            stored = Stored::Loading;
        }
        Ok(Self {
            place,
            files: RecentFiles::default(),
            stored,
            early: Vec::new(),
            hidden: BTreeSet::new(),
            checked: BTreeMap::new(),
            is_checking: false,
            messages: Vec::new(),
            disk,
            checks,
        })
    }

    /// Whether the list is kept when Logsy closes.
    pub fn is_stored(&self) -> bool {
        self.place.is_some()
    }

    /// Whether the stored list is being read or written.
    pub fn is_busy(&self) -> bool {
        self.stored != Stored::Same
    }

    /// Whether a task looks at the listed files.
    pub fn is_checking(&self) -> bool {
        self.is_checking
    }

    /// What the user has to know about the stored list, since the last call.
    pub fn take_messages(&mut self) -> Vec<String> {
        std::mem::take(&mut self.messages)
    }

    /// Records that the user looks at the file at `path`: it comes first now.
    pub fn used(&mut self, path: &Path) {
        self.hidden.remove(&key(path));
        if self.files.iter().next().map(key) == Some(key(path)) {
            return;
        }
        self.change(Change::Used(path.to_owned()));
    }

    /// Removes the file at `path` from the list, until it is used again. It
    /// stays open if it is.
    pub fn remove(&mut self, path: &Path) {
        self.hidden.insert(key(path));
        self.change(Change::Removed(path.to_owned()));
    }

    /// Removes every file from the list, also those of `history`.
    pub fn clear(&mut self, history: &SessionHistory) {
        self.hidden = history.iter().map(|entry| key(&entry.path)).collect();
        self.change(Change::Cleared);
    }

    /// The files, the last used first, and after them those of this session
    /// that are not among the stored ones.
    pub fn rows(&self, history: &SessionHistory) -> Vec<RecentRow> {
        let of_session: BTreeMap<OsString, bool> = history
            .iter()
            .map(|entry| (key(&entry.path), entry.state == SourceState::Open))
            .collect();
        let stored: BTreeSet<OsString> = self.files.iter().map(key).collect();
        let others = history.iter().map(|entry| entry.path.as_path());
        let others = others.filter(|path| {
            let key = key(path);
            !stored.contains(&key) && !self.hidden.contains(&key)
        });
        let rows = self.files.iter().chain(others).map(|path| RecentRow {
            path: path.to_owned(),
            is_open: of_session.get(&key(path)).copied(),
            check: self.check_of(path),
        });
        rows.collect()
    }

    /// Looks at each of `paths`, at most the first 100 of them, in a task: it
    /// opens and closes the file. For a file on a network share, Windows signs
    /// in to its server. Call it only when the user asks for the list.
    pub fn check<'p>(&mut self, paths: impl DoubleEndedIterator<Item = &'p Path>) {
        let mut listed = RecentFiles::new(most());
        for path in paths.rev() {
            // A path that cannot be made absolute cannot be listed either.
            let _ = listed.used(path);
        }
        self.checked.clear();
        let submitted = self.checks.submit(CHECK, move |context| {
            let cancel = context.cancellation_token();
            // Each answer was sent already, so the end says nothing more.
            let _: CheckOutcome =
                check_recent_files(&listed, cancel, |status| context.send_partial(status));
            TaskOutcome::Cancelled
        });
        // Refused while an earlier check hangs on a dead share. Then nothing
        // is known of the files, and the list says so.
        self.is_checking = submitted.is_ok();
    }

    /// Stops looking at the files: the list was closed.
    pub fn stop_checking(&mut self) {
        self.checks.close_view(CHECK);
        self.checked.clear();
        self.is_checking = false;
    }

    /// Takes over what the tasks found, and stores the list if it changed.
    /// Call it in every frame.
    pub fn poll(&mut self) {
        while let Some(update) = self.disk.try_next_update() {
            let UpdateKind::Finished(outcome) = update.kind else {
                continue;
            };
            match outcome {
                TaskOutcome::Completed(DiskAnswer::Loaded(loaded)) => self.take_loaded(loaded),
                TaskOutcome::Completed(DiskAnswer::Saved(result)) => self.take_saved(result),
                TaskOutcome::Cancelled | TaskOutcome::Panicked => {
                    self.messages.push(
                        "Logsy failed while it read or stored the list of recent files; the \
                         console has the details"
                            .to_owned(),
                    );
                    self.stored = Stored::Same;
                }
            }
        }
        while let Some(update) = self.checks.try_next_update() {
            match update.kind {
                UpdateKind::Partial(status) => {
                    self.checked.insert(status.path, status.unavailable);
                }
                UpdateKind::Finished(_) => self.is_checking = false,
                UpdateKind::Progress(_) => {}
            }
        }
        if self.stored == Stored::Changed {
            self.save();
        }
    }

    /// Stores the list if that is still to be done, and joins the threads.
    /// Run it on another thread than the UI: a check that hangs on a dead
    /// share is waited for, after the list was stored.
    ///
    /// # Errors
    ///
    /// Returns the [`RecentFilesError`] if the list could not be stored.
    pub fn shutdown(self) -> Result<(), RecentFilesError> {
        let Self {
            place,
            mut files,
            stored,
            early,
            disk,
            checks,
            ..
        } = self;
        // Waits for what it does now, so that the list below is the last word.
        disk.shutdown();
        let result = match place {
            Some(place)
                if stored != Stored::Same && (stored != Stored::Loading || !early.is_empty()) =>
            {
                if stored == Stored::Loading {
                    files = load_recent_files(&place, RecentFilesLimit::default()).files;
                    for change in &early {
                        apply(&mut files, change);
                    }
                }
                save_recent_files(&place, &files).map(|_| ())
            }
            _ => Ok(()),
        };
        checks.shutdown();
        result
    }

    fn change(&mut self, change: Change) {
        apply(&mut self.files, &change);
        if self.place.is_none() {
            return;
        }
        self.stored = match self.stored {
            Stored::Loading => {
                self.early.push(change);
                Stored::Loading
            }
            Stored::Same | Stored::Changed => Stored::Changed,
            Stored::Saving(_) => Stored::Saving(true),
        };
    }

    fn take_loaded(&mut self, loaded: LoadedRecentFiles) {
        if let RecentFilesOrigin::Unusable(reason) = &loaded.origin {
            self.messages.push(format!(
                "The list of recent files starts empty: {reason}. The old file is kept aside when \
                 a new list is stored."
            ));
        }
        self.files = loaded.files;
        let early = std::mem::take(&mut self.early);
        for change in &early {
            apply(&mut self.files, change);
        }
        self.stored = if early.is_empty() {
            Stored::Same
        } else {
            Stored::Changed
        };
    }

    fn take_saved(&mut self, result: Result<SavedRecentFiles, RecentFilesError>) {
        self.stored = match self.stored {
            Stored::Saving(true) => Stored::Changed,
            _ => Stored::Same,
        };
        match result {
            Ok(saved) => {
                if let Some(copy) = saved.kept_aside {
                    self.messages.push(format!(
                        "The old list of recent files is kept as {}.",
                        copy.display()
                    ));
                }
            }
            // It is tried again with the next change.
            Err(reason) => self.messages.push(reason.to_string()),
        }
    }

    fn save(&mut self) {
        let Some(place) = self.place.clone() else {
            return;
        };
        let files = self.files.clone();
        let submitted = self.disk.submit(DISK, move |_| {
            TaskOutcome::Completed(DiskAnswer::Saved(save_recent_files(&place, &files)))
        });
        self.stored = match submitted {
            Ok(_) => Stored::Saving(false),
            // The thread has not taken the last task yet: next frame.
            Err(OrchestratorError::QueueFull) => Stored::Changed,
            Err(error) => {
                self.messages.push(error.to_string());
                Stored::Same
            }
        };
    }

    fn check_of(&self, path: &Path) -> RecentCheck {
        match self.checked.get(path) {
            Some(None) => RecentCheck::Available,
            Some(Some(reason)) => RecentCheck::Unavailable(*reason),
            None if self.is_checking => RecentCheck::Checking,
            None => RecentCheck::NotChecked,
        }
    }
}

fn apply(files: &mut RecentFiles, change: &Change) {
    match change {
        Change::Used(path) => {
            // Refused only for a path that cannot be opened either.
            let _ = files.used(path);
        }
        Change::Removed(path) => {
            files.remove(path);
        }
        Change::Cleared => files.clear(),
    }
}

/// As long as a list can be.
fn most() -> RecentFilesLimit {
    RecentFilesLimit::new(MAX_RECENT_FILES_CEILING).unwrap_or_default()
}

/// What tells a file from another, as [`RecentFiles`] does.
fn key(path: &Path) -> OsString {
    path.as_os_str().to_ascii_lowercase()
}
