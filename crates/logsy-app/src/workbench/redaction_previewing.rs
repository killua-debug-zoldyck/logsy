//! Previewing a redacted export of the bookmarks: what the rules
//! would replace, found in a task by the same code as the export.

use std::sync::Arc;

use logsy_workspace::RedactionRules;

use super::evidence_exporting::{EvidenceAnswer, PREVIEW};
use crate::evidence::PreviewJob;
use crate::{RedactionDraft, RedactionPreview, RedactionStage, TaskOutcome, Workbench};

impl Workbench {
    /// Compiles `draft` and lists, in a task, every span that a redacted
    /// export of the [current bookmarks](Self::evidence_pick) would replace.
    /// Nothing is written. Nothing is started while an export or a preview
    /// runs. [`redaction_preview`](Self::redaction_preview) says what it
    /// found.
    pub fn preview_redaction(&mut self, draft: &RedactionDraft) {
        if self.evidence.is_busy() {
            return;
        }
        let (marked, _) = self.evidence_bookmarks();
        let job = draft.rules().and_then(|rules| {
            Ok(PreviewJob {
                records: self.evidence_records()?,
                rules,
                limits: self.config.search.regex,
                config: self.config.search.reading,
            })
        });
        let stage = match job {
            Ok(job) => {
                let submitted = self.evidence.tasks.submit(PREVIEW, move |context| {
                    let previewed = job.run(context.cancellation_token());
                    TaskOutcome::Completed(EvidenceAnswer::Previewed(previewed))
                });
                match submitted {
                    Ok(_) => RedactionStage::Previewing,
                    Err(error) => RedactionStage::Failed(error.to_string()),
                }
            }
            Err(why) => RedactionStage::Failed(why),
        };
        self.evidence.preview = Some(RedactionPreview {
            draft: draft.clone(),
            marked,
            stage,
            rules: None,
        });
        self.signal.updated();
    }

    /// The last preview of a redaction.
    pub fn redaction_preview(&self) -> Option<&RedactionPreview> {
        self.evidence.preview.as_ref()
    }

    /// Stops the preview. It found nothing then.
    pub fn cancel_redaction_preview(&mut self) {
        let preview = self.evidence.preview.as_mut();
        if let Some(preview) = preview.filter(|one| one.stage == RedactionStage::Previewing) {
            self.evidence.tasks.close_view(PREVIEW);
            preview.stage = RedactionStage::Cancelled;
            self.signal.updated();
        }
    }

    /// Whether the last preview is complete and of `draft` and the current
    /// bookmarks, so that a redacted export replaces what it shows.
    pub fn is_redaction_previewed(&self, draft: &RedactionDraft) -> bool {
        self.previewed_rules(draft).is_ok()
    }

    /// The rules that the preview of `draft` compiled.
    ///
    /// # Errors
    ///
    /// Says why there is no current preview of it.
    pub(super) fn previewed_rules(
        &self,
        draft: &RedactionDraft,
    ) -> Result<Arc<RedactionRules>, String> {
        let preview = self.evidence.preview.as_ref();
        let previewed = preview.filter(|one| matches!(one.stage, RedactionStage::Previewed { .. }));
        let Some(previewed) = previewed else {
            return Err("Preview the redaction before exporting it.".to_owned());
        };
        let (marked, _) = self.evidence_bookmarks();
        if &previewed.draft != draft || previewed.marked != marked {
            return Err(
                "The rules or the bookmarks changed since the preview: preview again.".to_owned(),
            );
        }
        previewed
            .rules
            .clone()
            .ok_or_else(|| "Preview the redaction before exporting it.".to_owned())
    }

    /// Takes over how a preview ended.
    pub(super) fn receive_preview(&mut self, outcome: TaskOutcome<EvidenceAnswer>) {
        let Some(preview) = self.evidence.preview.as_mut() else {
            return;
        };
        match outcome {
            TaskOutcome::Completed(EvidenceAnswer::Previewed(Ok(answer))) => {
                preview.stage = answer.stage;
                preview.rules = Some(answer.rules);
            }
            TaskOutcome::Completed(EvidenceAnswer::Previewed(Err(why))) => {
                preview.stage = RedactionStage::Failed(why);
            }
            TaskOutcome::Cancelled => preview.stage = RedactionStage::Cancelled,
            // Only exports answer so; they are not of this view.
            TaskOutcome::Completed(EvidenceAnswer::Exported(_)) => {}
            TaskOutcome::Panicked => {
                preview.stage = RedactionStage::Failed(
                    "Logsy failed while it previewed the redaction; the console has the details"
                        .to_owned(),
                );
            }
        }
    }
}
