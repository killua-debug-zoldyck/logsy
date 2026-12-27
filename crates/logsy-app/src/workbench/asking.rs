use logsy_index::{IndexError, LineScanner};
use logsy_io::DEFAULT_MAX_READ_LEN;
use logsy_model::{ByteOffset, FileGeneration};

use super::task_answer::{TaskAnswer, TaskFor};
use crate::{
    CopiedText, CopyOutcome, IndexedSource, LineTarget, OffsetTarget, OrchestratorError, Selection,
    SelectionError, TabId, TaskOutcome, TaskUpdate, UpdateKind, Workbench, copy_selection,
    go_to_line, go_to_offset,
};

/// Where to go in a source.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GoTo {
    /// To a line; the first one is 1.
    Line(u64),
    /// To the line of a byte; the first one is 0.
    Offset(u64),
}

/// A copy that ended.
#[derive(Clone, Debug)]
pub struct Copied {
    /// What was asked for, whatever is selected now.
    pub selection: Selection,
    /// The text for the clipboard, or why there is none.
    pub text: Result<CopiedText, String>,
}

/// What the user asked the tasks for, besides rows, and what came of it.
#[derive(Debug, Default)]
pub(super) struct Asked {
    /// The selection that the running copy reads.
    copying: Option<Selection>,
    copied: Option<Copied>,
    went: Option<Result<(), String>>,
}

/// What a task found for [`Workbench::go_to`].
#[derive(Clone, Copy, Debug)]
pub(super) struct Found {
    tab: TabId,
    generation: FileGeneration,
    /// Where to go.
    to: ByteOffset,
}

impl Workbench {
    /// Copies `selection`, of the tab that is shown, in a task.
    /// [`take_copied`](Self::take_copied) hands out the text. A copy that
    /// still runs is replaced.
    pub fn copy(&mut self, selection: Selection) {
        let limit = self.config.copy;
        if selection.is_empty() {
            return;
        }
        let view = self.view();
        let Some(view) = view.filter(|view| view.source.id() == selection.source()) else {
            return;
        };
        let now = view.now.clone();
        let submitted = self.reads.submit(TaskFor::Copy.view(), move |context| {
            let generation = now.index.generation();
            let copied = match now.index.index(generation) {
                Ok(index) => copy_selection(
                    &now.reader,
                    index.encoding(),
                    generation,
                    &selection,
                    limit,
                    context.cancellation_token(),
                ),
                Err(_) => Err(SelectionError::StaleGeneration {
                    given: selection.generation(),
                    current: generation,
                }),
            };
            let text = match copied {
                Ok(CopyOutcome::Cancelled) => return TaskOutcome::Cancelled,
                Ok(CopyOutcome::Copied(text)) => Ok(text),
                Err(error) => Err(error.to_string()),
            };
            TaskOutcome::Completed(TaskAnswer::Copied(Copied { selection, text }))
        });
        self.asked.copying = Some(selection);
        if let Err(error) = submitted {
            self.not_copied(not_started(&error));
        }
    }

    fn not_copied(&mut self, reason: String) {
        self.asked.copied = self.asked.copying.take().map(|selection| Copied {
            selection,
            text: Err(reason),
        });
    }

    /// A copy that ended since the last call.
    pub fn take_copied(&mut self) -> Option<Copied> {
        self.asked.copied.take()
    }

    /// Looks for a place in the tab that is shown, in a task, and then goes
    /// there. [`take_went`](Self::take_went) says how it ended.
    pub fn go_to(&mut self, wanted: GoTo) {
        let Some(view) = self.view() else {
            self.asked.went = Some(Err("no file is shown".to_owned()));
            return;
        };
        let (tab, source, now) = (view.tab, view.source.id(), view.now.clone());
        let submitted = self.reads.submit(TaskFor::GoTo.view(), move |context| {
            let generation = now.index.generation();
            let indexed = IndexedSource {
                source,
                generation,
                index: &now.index,
                reader: &now.reader,
            };
            let chunk = DEFAULT_MAX_READ_LEN.min(now.reader.limits().max_read_len());
            let found = LineScanner::new(chunk).and_then(|scanner| {
                let cancel = context.cancellation_token().clone();
                find(&indexed, &mut scanner.cancelled_by(cancel), wanted)
            });
            let found = match found {
                Ok(None) => return TaskOutcome::Cancelled,
                Ok(Some(Ok(to))) => Ok(Found {
                    tab,
                    generation,
                    to,
                }),
                Ok(Some(Err(reason))) => Err(reason),
                Err(error) => Err(error.to_string()),
            };
            TaskOutcome::Completed(TaskAnswer::WentTo(found))
        });
        if let Err(error) = submitted {
            self.asked.went = Some(Err(not_started(&error)));
        }
    }

    /// Stops looking for the place to go to.
    pub fn cancel_go_to(&mut self) {
        self.reads.cancel(TaskFor::GoTo.view());
        self.asked.went = None;
    }

    /// How the last [`go_to`](Self::go_to) ended, once: the view went there,
    /// or why not.
    pub fn take_went(&mut self) -> Option<Result<(), String>> {
        self.asked.went.take()
    }

    /// Takes `update` if it answers a copy or a go-to; otherwise gives it
    /// back.
    pub(super) fn take_asked(
        &mut self,
        update: TaskUpdate<TaskAnswer>,
    ) -> Option<TaskUpdate<TaskAnswer>> {
        let is_copy = update.view == TaskFor::Copy.view();
        if !is_copy && update.view != TaskFor::GoTo.view() {
            return Some(update);
        }
        match update.kind {
            UpdateKind::Finished(TaskOutcome::Completed(TaskAnswer::Copied(copied))) => {
                self.asked.copied = Some(copied);
            }
            UpdateKind::Finished(TaskOutcome::Completed(TaskAnswer::WentTo(found))) => {
                self.went_to(found);
            }
            UpdateKind::Finished(TaskOutcome::Panicked) => {
                let text = "Logsy failed while it read the file; the console has the details";
                if is_copy {
                    self.not_copied(text.to_owned());
                } else {
                    self.asked.went = Some(Err(text.to_owned()));
                }
            }
            // Cancelled: nobody waits for it.
            _ => {}
        }
        None
    }

    /// Moves the view to what was found.
    fn went_to(&mut self, found: Result<Found, String>) {
        let found = match found {
            Ok(found) => found,
            Err(reason) => {
                self.asked.went = Some(Err(reason));
                return;
            }
        };
        // What is shown changes only later in this poll, if the user has just
        // switched to another tab.
        let is_shown = self.session().active() == Some(found.tab);
        let view = self.view().filter(|view| {
            is_shown && view.tab == found.tab && view.rows.generation() == found.generation
        });
        let went = match view {
            Some(mut view) => {
                view.select(found.to, found.to);
                view.rows.to_offset(found.to);
                view.pause();
                Ok(())
            }
            None => Err("another file is shown now; try again".to_owned()),
        };
        self.asked.went = Some(went);
    }
}

/// `None` if it was cancelled; otherwise the byte to go to, or why there is
/// none.
fn find(
    source: &IndexedSource<'_>,
    scanner: &mut LineScanner,
    wanted: GoTo,
) -> Result<Option<Result<ByteOffset, String>>, IndexError> {
    Ok(Some(match wanted {
        GoTo::Line(line) => match go_to_line(source, scanner, line)? {
            LineTarget::At(position) => Ok(position.offset),
            LineTarget::LineZero => Err("The first line is line 1.".to_owned()),
            LineTarget::PastEnd { last_line: 0 } => Err("The file has no lines.".to_owned()),
            LineTarget::PastEnd { last_line } => {
                Err(format!("The last line of the file is {last_line}."))
            }
            LineTarget::Pending { indexed_lines, .. } => Err(format!(
                "Line {line} is not known yet: {indexed_lines} lines are indexed so far. Try \
                 again in a moment."
            )),
            LineTarget::Cancelled => return Ok(None),
        },
        GoTo::Offset(offset) => match go_to_offset(source, scanner, ByteOffset::new(offset))? {
            // Its line number is not needed to go there.
            OffsetTarget::At { character, .. } | OffsetTarget::Pending { character, .. } => {
                Ok(character)
            }
            OffsetTarget::PastEnd { len: 0 } => Err("The file is empty.".to_owned()),
            OffsetTarget::PastEnd { len } => Err(format!(
                "The last byte of the file is at offset {}.",
                len - 1
            )),
            OffsetTarget::Cancelled => return Ok(None),
        },
    }))
}

fn not_started(error: &OrchestratorError) -> String {
    match error {
        OrchestratorError::QueueFull => "Logsy is busy reading; try again".to_owned(),
        error => error.to_string(),
    }
}
