use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use logsy_model::CancellationToken;
use logsy_workspace::{SavedInvestigation, Workspace, WorkspaceError};

use super::omit_network::omit_network;
use super::task_answer::{TaskAnswer, TaskFor};
use crate::{TabContent, TaskOutcome, UpdateKind, Workbench};

#[derive(Default)]
pub(super) struct State {
    current: Option<PathBuf>,
    preview: Option<(PathBuf, SavedInvestigation)>,
    task: Option<Operation>,
    confirm_empty: bool,
    message: Option<String>,
    notes_dirty: bool,
    edited_during_save: bool,
    /// What the save in flight says of the charts it leaves out.
    charts_left_out: Option<&'static str>,
    pub(super) closing: Closing,
}

/// Whether Logsy waits for a save to close (the guard of unsaved notes).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Closing {
    #[default]
    No,
    /// Logsy closes when the save in flight is written.
    AfterSave,
    /// The save ended: written, or not.
    Saved(bool),
}

pub(super) enum SaveTarget {
    New(PathBuf),
    Current { path: PathBuf, allow_empty: bool },
}

enum Operation {
    Opening,
    Saving(Arc<AtomicBool>),
}

pub(super) enum ResultKind {
    Preview(PathBuf, SavedInvestigation),
    Saved(PathBuf),
    ConfirmEmpty,
}

pub(super) type Answer = Result<ResultKind, String>;

impl State {
    pub(super) fn note_changed(&mut self) {
        self.notes_dirty = true;
        self.edited_during_save = true;
    }

    pub(super) fn receive(&mut self, kind: UpdateKind<TaskAnswer>) {
        let UpdateKind::Finished(outcome) = kind else {
            return;
        };
        self.task = None;
        if self.closing == Closing::AfterSave {
            let saved = matches!(
                &outcome,
                TaskOutcome::Completed(TaskAnswer::Workspace(answer))
                    if matches!(**answer, Ok(ResultKind::Saved(_)))
            );
            self.closing = Closing::Saved(saved);
        }
        self.message = match outcome {
            TaskOutcome::Completed(TaskAnswer::Workspace(answer)) => match *answer {
                Ok(ResultKind::Preview(path, saved)) => {
                    self.preview = Some((path, saved));
                    None
                }
                Ok(ResultKind::Saved(path)) => {
                    let mut message = format!("Workspace saved to {}", path.display());
                    if let Some(charts) = self.charts_left_out {
                        message.push_str(". ");
                        message.push_str(charts);
                    }
                    self.notes_dirty = self.edited_during_save;
                    self.current = Some(path);
                    Some(message)
                }
                Ok(ResultKind::ConfirmEmpty) => {
                    self.confirm_empty = true;
                    None
                }
                Err(reason) => Some(reason),
            },
            TaskOutcome::Cancelled => Some("Workspace operation cancelled".into()),
            _ => Some("Workspace task failed".into()),
        };
    }
}

impl Workbench {
    /// Destination of Save workspace, if any.
    pub fn current_workspace(&self) -> Option<&Path> {
        self.workspace.current.as_deref()
    }

    /// Whether a workspace task is in flight.
    pub fn workspace_busy(&self) -> bool {
        self.workspace.task.is_some()
    }

    /// Can the pending save still be stopped before the first write?
    pub fn can_cancel_save(&self) -> bool {
        matches!(
            &self.workspace.task,
            Some(Operation::Saving(claimed)) if !claimed.load(Ordering::Acquire)
        )
    }

    /// Whether an empty save would remove saved sources.
    pub fn needs_empty_confirmation(&self) -> bool {
        self.workspace.confirm_empty
    }

    /// The investigation waiting for consent. No source has been accessed.
    pub fn workspace_preview(&self) -> Option<&SavedInvestigation> {
        self.workspace.preview.as_ref().map(|(_, saved)| saved)
    }

    /// The last workspace result, once.
    pub fn take_workspace_message(&mut self) -> Option<String> {
        self.workspace.message.take()
    }

    /// Read only the workspace, leaving the current tabs alone.
    pub fn open_workspace(&mut self, path: PathBuf) {
        self.workspace_task(Operation::Opening, move |cancel| {
            if cancel.is_cancelled() {
                return Err("Open cancelled".into());
            }
            let db = Workspace::open(&path).map_err(workspace_error)?;
            if cancel.is_cancelled() {
                return Err("Open cancelled".into());
            }
            let saved = db.investigation().map_err(workspace_error)?;
            Ok(ResultKind::Preview(path, saved))
        });
    }

    pub(crate) fn unsaved_notes(&self) -> bool {
        self.workspace.notes_dirty || self.changed_draft()
    }

    fn prepare_notes(&mut self) -> bool {
        if self.changed_draft() {
            if let Some(mark) = self.note_draft().map(|draft| draft.marked)
                && self.session.source(mark.position().source).is_none()
            {
                self.workspace.message = Some(
                    "Save stopped. Reopen the file for the edited bookmark or cancel the note."
                        .into(),
                );
                return false;
            }
            self.finish_note(true);
            if let Some(draft) = self.note_draft() {
                let reason = draft.error.map(|e| e.to_string()).unwrap_or_default();
                self.workspace.message =
                    Some(format!("Save stopped. Check the bookmark note. {reason}"));
                return false;
            }
        }
        self.workspace.edited_during_save = false;
        true
    }

    /// Save to a new file. An existing file is always refused.
    pub fn save_workspace_as(&mut self, path: PathBuf) {
        if !self.prepare_notes() {
            return;
        }
        let snapshot = self.session.snapshot();
        self.start_save(SaveTarget::New(path), move |cancel| {
            snapshot.for_save(cancel)
        });
    }

    /// Update the current complete workspace.
    pub fn save_workspace(&mut self) {
        self.save_current(false);
    }

    /// Saves the workspace, and closes Logsy once it is written (the guard
    /// of unsaved notes). A save that cannot start, fails, is cancelled or
    /// asks first keeps Logsy open; [`Self::take_close_after_save`] says
    /// which.
    pub fn save_and_close(&mut self) {
        // A save that is already under way may not hold the latest notes.
        let started = !self.workspace_busy() && {
            self.save_workspace();
            self.workspace_busy()
        };
        self.workspace.closing = if started {
            Closing::AfterSave
        } else {
            Closing::Saved(false)
        };
    }

    /// Once the save asked by [`Self::save_and_close`] has ended: whether
    /// Logsy may close, with nothing left unsaved.
    pub fn take_close_after_save(&mut self) -> Option<bool> {
        let Closing::Saved(saved) = self.workspace.closing else {
            return None;
        };
        self.workspace.closing = Closing::No;
        Some(saved && !self.unsaved_notes())
    }

    /// Allow a pending empty save to replace the current investigation.
    pub fn confirm_empty_save(&mut self) {
        if std::mem::take(&mut self.workspace.confirm_empty) {
            self.save_current(true);
        }
    }

    fn save_current(&mut self, allow_empty: bool) {
        if let Some(path) = self.workspace.current.clone() {
            if !self.prepare_notes() {
                return;
            }
            let snapshot = self.session.snapshot();
            self.start_save(SaveTarget::Current { path, allow_empty }, move |cancel| {
                snapshot.for_save(cancel)
            });
        } else {
            self.workspace.message = Some("Choose Save as to create a new workspace first.".into());
        }
    }

    pub(super) fn start_save(
        &mut self,
        target: SaveTarget,
        prepare: impl FnOnce(&CancellationToken) -> Result<SavedInvestigation, String> + Send + 'static,
    ) {
        let claimed = Arc::new(AtomicBool::new(false));
        let signal = Arc::clone(&self.signal);
        self.workspace.charts_left_out = charts_left_out(self.session.tabs(), self.counting.shown);
        self.workspace_task(Operation::Saving(Arc::clone(&claimed)), move |cancel| {
            let saved = prepare(cancel)?;
            // Cancellation and writing compete for the same one-shot claim.
            // A late return from a blocked read can never write after Cancel.
            if cancel.is_cancelled() || claimed.swap(true, Ordering::AcqRel) {
                return Err("Save cancelled".into());
            }
            signal.updated();
            let path = match target {
                SaveTarget::New(path) => {
                    Workspace::create_investigation(&path, &saved).map_err(workspace_error)?;
                    path
                }
                SaveTarget::Current { path, allow_empty } => {
                    let mut db = Workspace::open(&path).map_err(workspace_error)?;
                    if !db
                        .save_with_confirmation(&saved, allow_empty)
                        .map_err(workspace_error)?
                    {
                        return Ok(ResultKind::ConfirmEmpty);
                    }
                    path
                }
            };
            Ok(ResultKind::Saved(path))
        });
    }

    fn workspace_task(
        &mut self,
        operation: Operation,
        job: impl FnOnce(&CancellationToken) -> Answer + Send + 'static,
    ) {
        if self.workspace_busy() || self.workspace.preview.is_some() || self.workspace.confirm_empty
        {
            return;
        }
        self.workspace.message = None;
        let result = self
            .reads
            .submit(TaskFor::Workspace.view(), move |context| {
                let answer = job(context.cancellation_token());
                TaskOutcome::Completed(TaskAnswer::Workspace(Box::new(answer)))
            });
        match result {
            Ok(_) => self.workspace.task = Some(operation),
            Err(error) => self.workspace.message = Some(error.to_string()),
        }
        self.signal.updated();
    }

    /// Decline a confirmation or abandon a save still reading evidence.
    pub fn cancel_workspace(&mut self) {
        self.workspace.preview = None;
        self.workspace.confirm_empty = false;
        if let Some(Operation::Saving(claimed)) = &self.workspace.task
            && !claimed.swap(true, Ordering::AcqRel)
        {
            self.reads.close_view(TaskFor::Workspace.view());
            self.workspace.task = None;
            self.workspace.message =
                Some("Save cancelled. No workspace changes were written.".into());
            if self.workspace.closing == Closing::AfterSave {
                self.workspace.closing = Closing::Saved(false);
            }
        }
        self.signal.updated();
    }

    /// Replace all tabs and closed-tab history after explicit consent.
    /// A partial restore must be saved under a new name.
    pub fn confirm_workspace(&mut self, include_network: bool) {
        let Some((path, mut saved)) = self.workspace.preview.take() else {
            return;
        };
        let partial = !include_network && omit_network(&mut saved);
        if let Err(error) = self.session.replace_investigation(saved) {
            self.workspace.message = Some(error.to_string());
            return;
        }
        self.end_search();
        self.timelining.forget();
        self.counting.forget();
        self.going.forget();
        self.reads.close_view(TaskFor::Copy.view());
        self.reads.close_view(TaskFor::GoTo.view());
        self.asked = Default::default();
        self.bookmarking = Default::default();
        self.workspace.notes_dirty = false;
        self.workspace.current = (!partial).then_some(path);
        if partial {
            self.workspace.message = Some(
                "Network tabs and bookmarks remain in the original workspace. \
                 Use Save as for this subset."
                    .into(),
            );
        }
        self.signal.updated();
    }
}

// A Windows lock covering the database header can fail the first read
// before SQLite reaches its own locking protocol. Only report a conflict
// when a nonblocking shared lock confirms it.
fn workspace_error(error: WorkspaceError) -> String {
    if let WorkspaceError::Database { path, .. } = &error
        && let Ok(file) = std::fs::File::open(path)
        && matches!(
            file.try_lock_shared(),
            Err(std::fs::TryLockError::WouldBlock)
        )
    {
        return WorkspaceError::Busy { path: path.clone() }.to_string();
    }
    error.to_string()
}

/// What a save says of the charts, which a workspace does not keep (ADR
/// 0021): the Events chart if `events` is shown, and a Metrics tab among
/// `tabs`; `None` without either.
fn charts_left_out(tabs: &[crate::Tab], events: bool) -> Option<&'static str> {
    let metrics = tabs
        .iter()
        .any(|tab| matches!(tab.content(), TabContent::Metrics(_)));
    match (events, metrics) {
        (true, true) => Some("The Events and Metrics charts are not saved in a workspace."),
        (true, false) => Some("The Events chart is not saved in a workspace."),
        (false, true) => Some("The Metrics chart is not saved in a workspace."),
        (false, false) => None,
    }
}
