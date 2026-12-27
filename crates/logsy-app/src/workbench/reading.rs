//! Choosing how to read a source over time, and the task that suggests it.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use std::time::{Duration, Instant};

use logsy_model::{FileGeneration, SourceId};
use logsy_parser::ProfileLimits;

use crate::source_reading::{LabelInput, SAMPLE_BYTES, suggest_reading};
use crate::{
    Orchestrator, OrchestratorConfig, OrchestratorError, ReadingChoice, ReadingChoiceError,
    ReadingLabel, ReadingSuggestion, TaskOutcome, UpdateKind, UpdateSignal, ViewId, Workbench,
};

/// Answers that can wait.
const WAITING_ANSWERS: usize = 8;
/// How long after a failed read it can be asked again, so that a window that
/// asks in every frame does not read without pause. **Provisional**.
const RETRY_AFTER: Duration = Duration::from_secs(2);

/// How far the suggestion for a source is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Suggested {
    /// A task looks at the file.
    Waiting,
    /// What it found, boxed: it holds the counts of every profile.
    Ready(Box<ReadingSuggestion>),
    /// The file could not be read.
    Failed(String),
}

type Answer = Result<Option<ReadingSuggestion>, String>;

/// One suggestion and what it is of.
struct Asked {
    generation: FileGeneration,
    /// The length that was known when it was asked for.
    len: u64,
    /// When the answer came.
    answered: Instant,
    suggested: Suggested,
    /// The answer before, while it is asked again, so that looking again
    /// changes nothing on screen.
    before: Option<Suggested>,
}

impl Asked {
    /// Whether asking again can give another answer, for a file that is
    /// `len` long now.
    fn is_outdated(&self, len: u64) -> bool {
        match &self.suggested {
            Suggested::Waiting => false,
            // Only the start of a file is looked at.
            Suggested::Ready(found) => {
                found.profile.is_none() && len > self.len && self.len < SAMPLE_BYTES
            }
            Suggested::Failed(_) => self.answered.elapsed() >= RETRY_AFTER,
        }
    }
}

/// The suggestions, made on a thread of their own, one after another.
pub(super) struct Suggesting {
    tasks: Orchestrator<Answer>,
    suggestions: BTreeMap<SourceId, Asked>,
    /// The sources that the user chose not to read in time order in this
    /// session. It is not saved, and not kept for the path.
    declined: BTreeSet<SourceId>,
}

impl Suggesting {
    pub(super) fn start(signal: Arc<UpdateSignal>) -> Result<Self, OrchestratorError> {
        let waiting = crate::DEFAULT_TASK_QUEUE_CAPACITY;
        let config = OrchestratorConfig::new(1, waiting, WAITING_ANSWERS)?;
        Ok(Self {
            tasks: Orchestrator::start_waking(config, signal)?,
            suggestions: BTreeMap::new(),
            declined: BTreeSet::new(),
        })
    }

    pub(super) fn shutdown(self) {
        self.tasks.shutdown();
    }
}

fn view(source: SourceId) -> ViewId {
    ViewId::from_raw(source.get())
}

impl Workbench {
    /// Takes the user's choice for `source`, as
    /// [`Session::set_reading`](crate::Session::set_reading) does. What was
    /// read with the choice before stays as it is.
    ///
    /// # Errors
    ///
    /// As [`Session::set_reading`](crate::Session::set_reading).
    pub fn set_reading(
        &mut self,
        source: SourceId,
        choice: ReadingChoice,
    ) -> Result<(), ReadingChoiceError> {
        let has_profile = choice.profile.is_some();
        self.session.set_reading(source, choice)?;
        if has_profile {
            self.suggesting.declined.remove(&source);
        }
        Ok(())
    }

    /// Reads `source` as text only, as "Don't read this file" chooses: it
    /// has no profile, and it is said to be text only even if a profile is
    /// suggested for it.
    ///
    /// # Errors
    ///
    /// As [`Session::set_reading`](crate::Session::set_reading).
    pub fn decline_reading(&mut self, source: SourceId) -> Result<(), ReadingChoiceError> {
        self.session.set_reading(source, ReadingChoice::default())?;
        if self.session.source(source).is_some() {
            self.suggesting.declined.insert(source);
        }
        Ok(())
    }

    /// Whether the user chose not to read `source` in time order in this
    /// session ("Don't read this file").
    pub fn is_declined(&self, source: SourceId) -> bool {
        self.suggesting.declined.contains(&source)
    }

    /// The one label that says how `source` is read; `None` if it is not
    /// open.
    pub fn reading_label(&self, source: SourceId) -> Option<ReadingLabel> {
        let open = self.session.source(source)?;
        Some(ReadingLabel::of(&LabelInput {
            stage: open.stage(),
            choice: open.reading(),
            declined: self.suggesting.declined.contains(&source),
            suggested: self.last_suggestion(source),
        }))
    }

    /// Asks for a suggestion for `source`, unless there is one already. It is
    /// made again if nothing was found and the file has grown since, or if the
    /// file could not be read a while ago. It changes no choice. Does nothing
    /// while the source is not open.
    pub fn suggest_reading(&mut self, source: SourceId) {
        let Some(file) = self.session.source(source).and_then(|source| source.file()) else {
            return;
        };
        let file = file.clone();
        let len = self.sources.get(&source).map_or(0, |now| now.source_len);
        // One of another generation is dropped in `poll_suggestions`.
        let known = self.suggesting.suggestions.get(&source);
        if known.is_some_and(|asked| !asked.is_outdated(len)) {
            return;
        }
        let config = self.config.search.reading;
        let generation = file.generation;
        let submitted = self.suggesting.tasks.submit(view(source), move |context| {
            TaskOutcome::Completed(suggest_reading(
                &file.reader,
                file.encoding,
                source,
                file.generation,
                &ProfileLimits::default(),
                &config,
                context.cancellation_token(),
            ))
        });
        // The answer before is kept until the new one comes, if it is of
        // the same file.
        let before = known
            .filter(|asked| asked.generation == generation)
            .map(|asked| asked.suggested.clone());
        let suggested = match submitted {
            Ok(_) => Suggested::Waiting,
            // Asked for again later.
            Err(OrchestratorError::QueueFull) => return,
            Err(error) => Suggested::Failed(error.to_string()),
        };
        let asked = Asked {
            generation,
            len,
            answered: Instant::now(),
            suggested,
            before,
        };
        self.suggesting.suggestions.insert(source, asked);
    }

    /// The suggestion for `source`, if it was asked for.
    pub fn suggestion(&self, source: SourceId) -> Option<&Suggested> {
        let suggestion = self.suggesting.suggestions.get(&source);
        suggestion.map(|asked| &asked.suggested)
    }

    /// The last answer for `source`: while it is asked again, the one
    /// before, so that what is shown of it does not change until the new
    /// one comes.
    pub fn last_suggestion(&self, source: SourceId) -> Option<&Suggested> {
        let asked = self.suggesting.suggestions.get(&source)?;
        match (&asked.suggested, &asked.before) {
            (Suggested::Waiting, Some(before)) => Some(before),
            (now, _) => Some(now),
        }
    }

    /// Takes over the suggestions, and drops those of files that are not open
    /// any more.
    pub(super) fn poll_suggestions(&mut self) {
        let (session, suggesting) = (&self.session, &mut self.suggesting);
        for _ in 0..WAITING_ANSWERS {
            let Some(update) = suggesting.tasks.try_next_update() else {
                break;
            };
            let source = SourceId::from_raw(update.view.get());
            let UpdateKind::Finished(outcome) = update.kind else {
                continue;
            };
            let Some(asked) = suggesting.suggestions.get_mut(&source) else {
                continue;
            };
            asked.suggested = match outcome {
                TaskOutcome::Completed(Ok(Some(suggestion))) => {
                    Suggested::Ready(Box::new(suggestion))
                }
                TaskOutcome::Completed(Err(why)) => Suggested::Failed(why),
                TaskOutcome::Panicked => Suggested::Failed(
                    "Logsy failed while it looked at the file; the console has the details"
                        .to_owned(),
                ),
                // Nothing cancels one that is still wanted.
                TaskOutcome::Completed(Ok(None)) | TaskOutcome::Cancelled => continue,
            };
            asked.answered = Instant::now();
            asked.before = None;
        }
        let tasks = &mut suggesting.tasks;
        let is_open = |source: &SourceId| session.source(*source).is_some();
        suggesting.declined.retain(is_open);
        suggesting.suggestions.retain(|source, asked| {
            let file = session.source(*source).and_then(|source| source.file());
            let is_current = file.is_some_and(|file| file.generation == asked.generation);
            if !is_current {
                tasks.close_view(view(*source));
            }
            is_current
        });
    }
}
