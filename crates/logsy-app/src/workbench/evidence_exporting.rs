//! Exporting the bookmarked records as evidence, in a task
//! of its own, so that writing holds up no reading. The preview of a
//! redaction ([`redaction_previewing`](super::redaction_previewing)) runs on
//! the same worker: one of the two at a time.

use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::Arc;

use logsy_model::SourceId;
use logsy_workspace::ExportOutcome;

use crate::evidence::{
    EvidenceJob, EvidenceRecords, JobContent, JobSource, PreviewAnswer, current_bookmarks,
};
use crate::{
    EvidenceChoice, EvidenceExportStatus, EvidencePick, EvidenceStage, Marked, Orchestrator,
    OrchestratorConfig, OrchestratorError, RedactionPreview, RedactionStage, TaskOutcome,
    UpdateKind, UpdateSignal, ViewId, Workbench,
};

/// One: an export or a preview is started only when none runs.
const WORKERS: usize = 1;
/// The one task, and one that was cancelled and has not seen it yet.
const WAITING_TASKS: usize = 2;
/// Their answers.
const WAITING_ANSWERS: usize = 4;

const EXPORT: ViewId = ViewId::from_raw(0);
pub(super) const PREVIEW: ViewId = ViewId::from_raw(1);

/// What a task answers with.
pub(super) enum EvidenceAnswer {
    /// How an export ended, with the name of its records file.
    Exported(Result<(ExportOutcome, &'static str), String>),
    /// What a preview found.
    Previewed(Result<PreviewAnswer, String>),
}

/// The last evidence export, the last preview, and their thread.
pub(super) struct EvidenceExporting {
    pub(super) tasks: Orchestrator<EvidenceAnswer>,
    current: Option<EvidenceExportStatus>,
    pub(super) preview: Option<RedactionPreview>,
}

impl EvidenceExporting {
    pub(super) fn start(signal: Arc<UpdateSignal>) -> Result<Self, OrchestratorError> {
        let config = OrchestratorConfig::new(WORKERS, WAITING_TASKS, WAITING_ANSWERS)?;
        Ok(Self {
            tasks: Orchestrator::start_waking(config, signal)?,
            current: None,
            preview: None,
        })
    }

    pub(super) fn shutdown(self) {
        self.tasks.shutdown();
    }

    /// Whether an export or a preview runs.
    pub(super) fn is_busy(&self) -> bool {
        let exporting = self.current.as_ref();
        let previewing = self.preview.as_ref();
        exporting.is_some_and(|one| one.stage == EvidenceStage::Exporting)
            || previewing.is_some_and(|one| one.stage == RedactionStage::Previewing)
    }
}

impl Workbench {
    /// The bookmarks that an export would take now: those of every open file
    /// that are neither stale nor unverified and whose file is read.
    pub fn evidence_pick(&self) -> EvidencePick {
        let (current, left_out) = self.evidence_bookmarks();
        let files: BTreeSet<SourceId> = current.iter().map(|one| one.position().source).collect();
        EvidencePick {
            records: current.len(),
            files: files.len(),
            left_out,
        }
    }

    /// Exports the [current bookmarks](Self::evidence_pick), in the order of
    /// their list, in a task, into the new folder `destination`, as `choice`
    /// says. A redacted export uses the rules of the
    /// [preview](Self::preview_redaction) of the same draft and bookmarks,
    /// and is refused without one. Nothing is started while an export or a
    /// preview runs. [`evidence_export`](Self::evidence_export) says how it
    /// ends.
    pub fn export_bookmarks(&mut self, destination: PathBuf, choice: EvidenceChoice) {
        if self.evidence.is_busy() {
            return;
        }
        let stage = match self.evidence_job(destination.clone(), &choice) {
            Ok(job) => {
                let submitted = self.evidence.tasks.submit(EXPORT, move |context| {
                    let exported = job.run(context.cancellation_token());
                    TaskOutcome::Completed(EvidenceAnswer::Exported(exported))
                });
                match submitted {
                    Ok(_) => EvidenceStage::Exporting,
                    Err(error) => EvidenceStage::Failed(error.to_string()),
                }
            }
            Err(why) => EvidenceStage::Failed(why),
        };
        self.evidence.current = Some(EvidenceExportStatus {
            destination,
            choice,
            stage,
        });
        self.signal.updated();
    }

    /// The last evidence export.
    pub fn evidence_export(&self) -> Option<&EvidenceExportStatus> {
        self.evidence.current.as_ref()
    }

    /// Stops the export. What it wrote is kept, without its mark of being
    /// complete.
    pub fn cancel_evidence_export(&mut self) {
        let current = self.evidence.current.as_mut();
        if let Some(current) = current.filter(|one| one.stage == EvidenceStage::Exporting) {
            self.evidence.tasks.close_view(EXPORT);
            current.stage = EvidenceStage::Cancelled;
            self.signal.updated();
        }
    }

    /// Takes over how the last export and the last preview ended.
    pub(super) fn poll_evidence_export(&mut self) {
        while let Some(update) = self.evidence.tasks.try_next_update() {
            let UpdateKind::Finished(outcome) = update.kind else {
                continue;
            };
            if update.view == PREVIEW {
                self.receive_preview(outcome);
            } else {
                self.receive_export(outcome);
            }
        }
    }

    fn receive_export(&mut self, outcome: TaskOutcome<EvidenceAnswer>) {
        let Some(current) = self.evidence.current.as_mut() else {
            return;
        };
        current.stage = match outcome {
            TaskOutcome::Completed(EvidenceAnswer::Exported(Ok((
                ExportOutcome::Completed(summary),
                name,
            )))) => EvidenceStage::Exported {
                records: summary.records,
                bytes: summary.bytes,
                records_file: current.destination.join(name),
            },
            TaskOutcome::Completed(EvidenceAnswer::Exported(Ok((
                ExportOutcome::Cancelled { .. },
                _,
            ))))
            | TaskOutcome::Cancelled => EvidenceStage::Cancelled,
            TaskOutcome::Completed(EvidenceAnswer::Exported(Err(why))) => {
                EvidenceStage::Failed(why)
            }
            // Only previews answer so; they are not of this view.
            TaskOutcome::Completed(EvidenceAnswer::Previewed(_)) => return,
            TaskOutcome::Panicked => EvidenceStage::Failed(
                "Logsy failed while it exported the evidence; the console has the details"
                    .to_owned(),
            ),
        };
    }

    /// The bookmarks to export, in the order of their list, and how many
    /// are left out.
    pub(super) fn evidence_bookmarks(&self) -> (Vec<Marked>, usize) {
        let listed = self.listed_bookmarks();
        current_bookmarks(&listed, |at| self.reader_for(at).is_some())
    }

    /// What exporting the current bookmarks as `choice` says reads, or why
    /// there is nothing to export.
    fn evidence_job(
        &self,
        destination: PathBuf,
        choice: &EvidenceChoice,
    ) -> Result<EvidenceJob, String> {
        let content = match choice {
            EvidenceChoice::Raw => JobContent::Raw,
            EvidenceChoice::Redacted(draft) => JobContent::Redacted(self.previewed_rules(draft)?),
        };
        Ok(EvidenceJob {
            destination,
            content,
            records: self.evidence_records()?,
        })
    }

    /// The current bookmarks and their sources, or why there are none.
    pub(super) fn evidence_records(&self) -> Result<EvidenceRecords, String> {
        let (marked, left_out) = self.evidence_bookmarks();
        if marked.is_empty() {
            return Err(match left_out {
                0 => "There is nothing to export. Set a bookmark on a line first.".to_owned(),
                1 => "There is nothing to export: 1 bookmark is stale or unverified. Set a \
                      bookmark on a current line."
                    .to_owned(),
                many => format!(
                    "There is nothing to export: {many} bookmarks are stale or unverified. Set \
                     a bookmark on a current line."
                ),
            });
        }
        let wanted: BTreeSet<SourceId> = marked.iter().map(|one| one.position().source).collect();
        let sources = wanted
            .iter()
            .filter_map(|source| {
                let now = self.sources.get(source)?;
                let generation = now.index.generation();
                Some(JobSource {
                    source: *source,
                    generation,
                    reader: Arc::clone(&now.reader),
                    encoding: now.index.index(generation).ok()?.encoding(),
                    index: now.index.clone(),
                })
            })
            .collect();
        Ok(EvidenceRecords { sources, marked })
    }
}
