//! Exporting bookmarked records as investigation evidence:
//! what the user chose to export, the records that go out, the rules that
//! redact them and their preview, and how far each is.

mod current_bookmarks;
mod evidence_job;
mod evidence_records;
mod evidence_status;
mod marked_event;
mod preview_job;
mod preview_status;
mod redaction_draft;

pub(crate) use current_bookmarks::current_bookmarks;
pub(crate) use evidence_job::{EvidenceJob, JobContent};
pub(crate) use evidence_records::{EvidenceRecords, JobSource};
pub use evidence_status::{EvidenceChoice, EvidenceExportStatus, EvidencePick, EvidenceStage};
pub use preview_job::{MAX_PREVIEWED_SPANS, SHOWN_SPAN_BYTES};
pub(crate) use preview_job::{PreviewAnswer, PreviewJob};
pub use preview_status::{PreviewedSpan, RedactionPreview, RedactionStage};
pub use redaction_draft::{DraftRedaction, RedactionDraft};
