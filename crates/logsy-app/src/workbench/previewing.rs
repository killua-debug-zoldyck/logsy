//! Previewing how a profile reads one source, on threads of its own.

use std::sync::Arc;

use logsy_model::SourceId;

use crate::preview::{PreviewFailure, PreviewJob};
use crate::{
    ActivePreview, Orchestrator, OrchestratorConfig, OrchestratorError, PreviewFrom, PreviewReport,
    PreviewStage, ReadingChoice, Selection, SourceStage, TabContent, TabId, TabPlace, TaskOutcome,
    UpdateKind, UpdateSignal, ViewId, Workbench,
};

/// Two, so that a read that a dead share holds does not stop the next one.
const WORKERS: usize = 2;
/// Answers that can wait.
const WAITING_ANSWERS: usize = 4;
/// There is one preview at a time.
pub(super) const VIEW: ViewId = ViewId::from_raw(1);

type Answer = Result<PreviewReport, PreviewFailure>;

/// The preview and the threads that read it.
pub(super) struct Previewing {
    pub(super) tasks: Orchestrator<Answer>,
    current: Option<ActivePreview>,
    /// The open tabs that were shown, the last one last. It is not saved.
    pub(super) shown: Vec<TabId>,
}

impl Previewing {
    pub(super) fn start(signal: Arc<UpdateSignal>) -> Result<Self, OrchestratorError> {
        let waiting = crate::DEFAULT_TASK_QUEUE_CAPACITY;
        let config = OrchestratorConfig::new(WORKERS, waiting, WAITING_ANSWERS)?;
        Ok(Self {
            tasks: Orchestrator::start_waking(config, signal)?,
            current: None,
            shown: Vec::new(),
        })
    }

    /// Keeps that `tab` is shown now.
    pub(super) fn note_shown(&mut self, tab: TabId) {
        self.shown.retain(|shown| *shown != tab);
        self.shown.push(tab);
    }

    /// How long ago `tab` was shown: 0 for the one shown last, and the most
    /// for one that never was.
    pub(super) fn shown_ago(&self, tab: TabId) -> usize {
        let mut shown = self.shown.iter().rev();
        shown.position(|one| *one == tab).unwrap_or(usize::MAX)
    }

    pub(super) fn shutdown(self) {
        self.tasks.shutdown();
    }
}

impl Workbench {
    /// Previews how `choice` reads `source`, in a task, in place of any
    /// preview before. It changes no choice and moves no view.
    pub fn preview(&mut self, source: SourceId, choice: &ReadingChoice, from: PreviewFrom) {
        // Before anything can fail: the answer of the preview before must not
        // replace what is said now.
        self.close_preview();
        let job = self.preview_job(source, choice, from);
        let generation = job.as_ref().ok().map(|job| job.file.generation);
        let submitted = job.and_then(|job| {
            let submitted = self.previewing.tasks.submit(VIEW, move |context| {
                match job.run(context.cancellation_token()) {
                    Some(answer) => TaskOutcome::Completed(answer),
                    None => TaskOutcome::Cancelled,
                }
            });
            submitted.map_err(|error| match error {
                OrchestratorError::QueueFull => "Logsy is busy reading; try again".to_owned(),
                error => error.to_string(),
            })
        });
        let stage = match submitted {
            Ok(_) => PreviewStage::Reading,
            Err(why) => PreviewStage::Failed(why),
        };
        self.previewing.current = Some(ActivePreview {
            source,
            from,
            generation,
            stage,
            fault: None,
        });
    }

    fn preview_job(
        &self,
        source: SourceId,
        choice: &ReadingChoice,
        from: PreviewFrom,
    ) -> Result<PreviewJob, String> {
        let file = match self.session.source(source).map(|one| one.stage()) {
            None => return Err("the source was closed".to_owned()),
            Some(SourceStage::Opening) => return Err("the file is still being opened".to_owned()),
            Some(SourceStage::Failed { reason }) => {
                return Err(format!("the file is not open: {reason}"));
            }
            Some(SourceStage::Open(file)) => file.clone(),
        };
        let mark = match from {
            PreviewFrom::Start => None,
            PreviewFrom::Marked => {
                let mark = self.marked_line(source);
                let mark = mark.ok_or("no line of this file is marked")?;
                let now = self.sources.get(&source);
                let now = now.ok_or("the file is not indexed yet; try again in a moment")?;
                Some((mark, Arc::new(now.clone())))
            }
        };
        Ok(PreviewJob {
            source,
            file,
            choice: choice.clone(),
            mark,
            config: self.config.search.reading,
            text: self.config.search.text,
        })
    }

    /// The preview, if one was asked for and not closed.
    pub fn preview_state(&self) -> Option<&ActivePreview> {
        self.previewing.current.as_ref()
    }

    /// Whether the file is another one than the preview reads.
    pub fn is_preview_stale(&self) -> bool {
        let Some(preview) = &self.previewing.current else {
            return false;
        };
        let file = self
            .session
            .source(preview.source)
            .and_then(|one| one.file());
        let now = file.map(|file| file.generation);
        preview
            .generation
            .is_some_and(|read| now.is_some_and(|now| now != read))
    }

    /// Stops and drops the preview.
    pub fn close_preview(&mut self) {
        self.previewing.tasks.close_view(VIEW);
        self.previewing.current = None;
    }

    /// The mark in the tab of `source` that was shown last of those that have
    /// one. A mark of the file as it is now goes before an older one.
    pub fn marked_line(&self, source: SourceId) -> Option<Selection> {
        let file = self.session.source(source).and_then(|one| one.file());
        let current = file.map(|file| file.generation);
        let mut marks: Vec<_> = self
            .session
            .tabs()
            .iter()
            .filter(|tab| tab.source() == Some(source))
            .filter_map(|tab| match tab.content() {
                TabContent::Source(source) => match source.place() {
                    TabPlace::Ready { selection, .. } => Some((tab.id(), (*selection)?)),
                    TabPlace::Pending(_) => None,
                },
                TabContent::Timeline(_) | TabContent::Metrics(_) => None,
            })
            .collect();
        // Those that were never shown keep their order, after the others.
        marks.sort_by_key(|(tab, mark)| {
            let ago = self.previewing.shown_ago(*tab);
            (Some(mark.generation()) != current, ago)
        });
        marks.first().map(|(_, mark)| *mark)
    }

    /// Takes over the answer of the preview, and drops the preview of a source
    /// that was closed.
    pub(super) fn poll_preview(&mut self) {
        let session = &self.session;
        self.previewing
            .shown
            .retain(|tab| session.tab(*tab).is_some());
        let closed = |preview: &ActivePreview| session.source(preview.source).is_none();
        if self.previewing.current.as_ref().is_some_and(closed) {
            self.close_preview();
        }
        while let Some(update) = self.previewing.tasks.try_next_update() {
            let UpdateKind::Finished(outcome) = update.kind else {
                continue;
            };
            let Some(current) = &mut self.previewing.current else {
                continue;
            };
            current.stage = match outcome {
                TaskOutcome::Completed(Ok(report)) => PreviewStage::Ready(Box::new(report)),
                TaskOutcome::Completed(Err(failure)) => {
                    current.fault = failure.fault;
                    PreviewStage::Failed(failure.why)
                }
                TaskOutcome::Panicked => PreviewStage::Failed(
                    "Logsy failed while it previewed the file; the console has the details"
                        .to_owned(),
                ),
                // Nothing cancels one that is still wanted.
                TaskOutcome::Cancelled => continue,
            };
        }
    }
}
