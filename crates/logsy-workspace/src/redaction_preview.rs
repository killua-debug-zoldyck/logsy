use std::ops::ControlFlow;

use logsy_model::{CancellationToken, EventRef};

use crate::evidence_source::find_source;
use crate::record_redaction::{Piece, RecordEnd, redact_record};
use crate::{EvidenceSource, ExportError, Redaction, RedactionRules};

/// How a preview ended, and how many redactions it listed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PreviewOutcome {
    /// Every record was looked at.
    Completed {
        /// Redactions listed.
        redactions: u64,
    },
    /// `visit` asked to stop.
    Stopped {
        /// Redactions listed.
        redactions: u64,
    },
    /// The token was cancelled.
    Cancelled {
        /// Redactions listed.
        redactions: u64,
    },
}

/// Lists what a redacted export of `records` would replace: passes
/// each [`Redaction`], with its exact source bytes and its replacement, to
/// `visit` in order, until it breaks or `cancel` is cancelled.
///
/// Nothing is written. [`export_evidence`](crate::export_evidence) runs the
/// same code, so as long as the source and the rules are the same it replaces
/// exactly these spans. A preview shows what the rules find, not what they
/// miss: the rest of each record is exported as it is.
///
/// # Errors
///
/// Returns the [`ExportError`] that the export would stop with: an unknown
/// source, a stale generation, a record the source no longer holds, a read
/// error, or a line too long to search completely.
pub fn preview_redaction<'r>(
    sources: &[EvidenceSource<'_>],
    records: &[EventRef],
    rules: &'r RedactionRules,
    cancel: &CancellationToken,
    mut visit: impl FnMut(&Redaction<'r>) -> ControlFlow<()>,
) -> Result<PreviewOutcome, ExportError> {
    let mut redactions = 0u64;
    for (index, event) in records.iter().enumerate() {
        let source = find_source(sources, index, *event)?;
        let end = redact_record(source, index, *event, rules, cancel, &mut |piece| {
            Ok(match piece {
                Piece::Kept(_) => ControlFlow::Continue(()),
                Piece::Replaced(redaction) => {
                    redactions += 1;
                    visit(&redaction)
                }
            })
        })?;
        match end {
            RecordEnd::Complete => {}
            RecordEnd::Stopped => return Ok(PreviewOutcome::Stopped { redactions }),
            RecordEnd::Cancelled => return Ok(PreviewOutcome::Cancelled { redactions }),
        }
    }
    Ok(PreviewOutcome::Completed { redactions })
}
