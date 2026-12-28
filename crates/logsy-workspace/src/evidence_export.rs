use std::ops::ControlFlow;
use std::path::Path;

use logsy_model::{CancellationToken, EventRef};

use crate::evidence_manifest::{
    Exported, MANIFEST_FILE, header, record_line, redaction_line, rule_line, trailer,
};
use crate::evidence_source::{find_source, read_exactly};
use crate::new_file::{NewFile, create_new_folder};
use crate::record_redaction::{Piece, RecordEnd, redact_record};
use crate::replacement_text::encode;
use crate::{EvidenceSource, ExportError, RedactionRules};

/// What a completed export holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ExportSummary {
    /// Records exported, or rows of chart data.
    pub records: u64,
    /// Bytes in the records or data file.
    pub bytes: u64,
    /// Spans replaced by a redacted evidence export; 0 for any other export.
    /// A redacted export with 0 found nothing to hide: check the rules.
    pub redactions: u64,
}

/// Whether evidence leaves Logsy with its secrets. There is no default:
/// every export says which one it is.
#[derive(Clone, Copy, Debug)]
pub enum EvidenceContent<'a> {
    /// The records exactly as logged, with every secret in them.
    UnredactedRaw,
    /// The records with every match of the rules replaced.
    Redacted(&'a RedactionRules),
}

impl EvidenceContent<'_> {
    /// The name of the records file in the export's folder, which says
    /// what it holds: `records.raw` or `records.redacted`.
    pub fn records_file(&self) -> &'static str {
        match self {
            Self::UnredactedRaw => "records.raw",
            Self::Redacted(_) => "records.redacted",
        }
    }
}

/// How an export ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExportOutcome {
    /// Everything was written, and the mark that says so written last.
    Completed(ExportSummary),
    /// The token was cancelled after `records` records or rows; the export
    /// is not marked complete.
    Cancelled {
        /// Records or rows written before the cancellation.
        records: u64,
    },
}

/// Exports `records` as investigation evidence into the new
/// folder `destination`, with the `content` the caller chose.
///
/// The folder must not exist: an export never overwrites a file or folder.
/// It receives two new files:
///
/// - the records in selection order, each after a line feed (in its
///   source's encoding) that ends the one before, so that a reader sees one
///   record per line or block. For
///   [`EvidenceContent::UnredactedRaw`] this is `records.raw`, each record's
///   bytes exactly as in its source (any encoding, terminators between its
///   lines included). For [`EvidenceContent::Redacted`] it is
///   `records.redacted`, the same bytes except that every match of the rules
///   is replaced by the rule's text in the source's encoding;
/// - `manifest.jsonl`: JSON Lines. A header (`format`, `version`,
///   `redacted`, `records_file`), for a redacted export the rules, then one
///   line per record with its provenance (`source`, `path`, `generation`,
///   byte `span`, `lines`) and where it is in the records file
///   (`export_span`), then a completion line written only after every byte is
///   on disk. In a redacted export each replaced span has its own line before
///   its record's, and a record with one is marked `"byte_exact":false`.
///
/// A redacted export replaces what [`preview_redaction`](crate::preview_redaction)
/// lists, and nothing else. It does not change paths, which the manifest
/// holds, and the manifest shows how long each replaced span was.
///
/// Sources are only read, through their `PositionedReader`s, in pieces of
/// at most the read limit. A record whose source is not given, whose
/// generation is not the open one, whose bytes the source no longer holds, or
/// that has a line too long to redact stops the export with an error;
/// `cancel` is checked before each record and each piece. An export that
/// stops early lacks the completion line; Logsy never deletes it.
///
/// # Errors
///
/// Returns an [`ExportError`] if the destination exists or cannot be
/// created, a record cannot be exported exactly or redacted completely, or
/// writing fails.
pub fn export_evidence(
    destination: &Path,
    sources: &[EvidenceSource<'_>],
    records: &[EventRef],
    content: EvidenceContent<'_>,
    cancel: &CancellationToken,
) -> Result<ExportOutcome, ExportError> {
    create_new_folder(destination)?;
    let mut output = Output {
        records: NewFile::create(destination.join(content.records_file()))?,
        manifest: NewFile::create(destination.join(MANIFEST_FILE))?,
        redactions: 0,
    };
    output.manifest.write(header(&content).as_bytes())?;
    if let EvidenceContent::Redacted(rules) = content {
        for (index, rule) in rules.rules().iter().enumerate() {
            output.manifest.write(rule_line(index, rule).as_bytes())?;
        }
    }

    for (index, event) in records.iter().enumerate() {
        let completed =
            !cancel.is_cancelled() && output.add_record(sources, index, *event, content, cancel)?;
        if !completed {
            output.records.finish()?;
            output.manifest.finish()?;
            return Ok(ExportOutcome::Cancelled {
                records: index as u64,
            });
        }
    }
    // The completion line is written only once every byte is on disk.
    output.records.finish()?;
    let summary = ExportSummary {
        records: records.len() as u64,
        bytes: output.records.len(),
        redactions: output.redactions,
    };
    let trailer = trailer(&summary, &content);
    output.manifest.write(trailer.as_bytes())?;
    output.manifest.finish()?;
    Ok(ExportOutcome::Completed(summary))
}

/// The two files of an export being written.
struct Output {
    records: NewFile,
    manifest: NewFile,
    redactions: u64,
}

impl Output {
    /// Writes one record and its manifest lines; `false` if cancelled.
    fn add_record(
        &mut self,
        sources: &[EvidenceSource<'_>],
        index: usize,
        event: EventRef,
        content: EvidenceContent<'_>,
        cancel: &CancellationToken,
    ) -> Result<bool, ExportError> {
        let source = find_source(sources, index, event)?;
        let encoding = source.encoding.encoding;
        if index > 0 {
            // Outside every record's `export_span`, which stays byte-exact.
            self.records.write(&encode(encoding, "\n"))?;
        }
        let (start, redactions_before) = (self.records.len(), self.redactions);
        let completed = match content {
            EvidenceContent::UnredactedRaw => {
                let span = (event.span().start().get(), event.span().end().get());
                read_exactly(source, index, event, span, cancel, |bytes| {
                    Ok(self.records.write(bytes)?)
                })?
            }
            EvidenceContent::Redacted(rules) => {
                let end = redact_record(source, index, event, rules, cancel, &mut |piece| {
                    match piece {
                        Piece::Kept(bytes) => self.records.write(bytes)?,
                        Piece::Replaced(redaction) => {
                            let from = self.records.len();
                            self.records
                                .write(&encode(encoding, redaction.replacement))?;
                            let written = from..self.records.len();
                            let line = redaction_line(&redaction, written);
                            self.manifest.write(line.as_bytes())?;
                            self.redactions += 1;
                        }
                    }
                    Ok(ControlFlow::Continue(()))
                })?;
                end == RecordEnd::Complete
            }
        };
        if completed {
            let exported = Exported {
                span: start..self.records.len(),
                redactions: matches!(content, EvidenceContent::Redacted(_))
                    .then(|| self.redactions - redactions_before),
            };
            let line = record_line(index, event, source.reader.path(), &exported);
            self.manifest.write(line.as_bytes())?;
        }
        Ok(completed)
    }
}
