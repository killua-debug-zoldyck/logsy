//! An evidence export, taken on the UI thread and run in a task.

use std::path::PathBuf;
use std::sync::Arc;

use logsy_model::CancellationToken;
use logsy_workspace::{EvidenceContent, ExportOutcome, RedactionRules, export_evidence};

use super::EvidenceRecords;

/// What the records file holds.
pub(crate) enum JobContent {
    Raw,
    /// With the rules that the preview compiled.
    Redacted(Arc<RedactionRules>),
}

/// An evidence export of bookmarks.
pub(crate) struct EvidenceJob {
    pub(crate) destination: PathBuf,
    pub(crate) content: JobContent,
    pub(crate) records: EvidenceRecords,
}

impl EvidenceJob {
    /// Finds every record, then exports them. Nothing is written before every
    /// record is found, so a refusal leaves no folder behind. Answers with
    /// the name of the records file.
    ///
    /// # Errors
    ///
    /// Says why a record cannot be found or exported.
    pub(crate) fn run(
        &self,
        cancel: &CancellationToken,
    ) -> Result<(ExportOutcome, &'static str), String> {
        let content = match &self.content {
            JobContent::Raw => EvidenceContent::UnredactedRaw,
            JobContent::Redacted(rules) => EvidenceContent::Redacted(rules),
        };
        let Some(records) = self.records.find(cancel)? else {
            let cancelled = ExportOutcome::Cancelled { records: 0 };
            return Ok((cancelled, content.records_file()));
        };
        let sources = self.records.evidence_sources();
        let outcome = export_evidence(&self.destination, &sources, &records, content, cancel);
        let outcome = outcome.map_err(|error| error.to_string())?;
        Ok((outcome, content.records_file()))
    }
}
