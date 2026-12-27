use logsy_io::{PositionedReader, ResolvedEncoding};
use logsy_model::{ByteOffset, ByteSpan, CancellationToken, EventRef, FileGeneration, SourceId};

use crate::ExportError;

/// One source records may be exported from: its open, read-only reader
/// (whose path goes into the provenance), its encoding, and the identity of
/// the file generation the reader is open on.
#[derive(Clone, Copy, Debug)]
pub struct EvidenceSource<'a> {
    /// The open source. Exporting only reads through it.
    pub reader: &'a PositionedReader,
    /// The encoding the user sees the source in, which is the one redaction
    /// searches it in. A raw export does not depend on it.
    pub encoding: ResolvedEncoding,
    /// The source's identity.
    pub source: SourceId,
    /// The file generation the reader is open on; records of any other
    /// generation describe other bytes and are refused.
    pub generation: FileGeneration,
}

/// The source of record `index`, if it is given and open on the record's
/// generation.
pub(crate) fn find_source<'s, 'a>(
    sources: &'s [EvidenceSource<'a>],
    index: usize,
    event: EventRef,
) -> Result<&'s EvidenceSource<'a>, ExportError> {
    let provenance = event.provenance();
    let source = sources
        .iter()
        .find(|source| source.source == provenance.source())
        .ok_or(ExportError::UnknownSource {
            record: index,
            source: provenance.source(),
        })?;
    if source.generation != provenance.generation() {
        return Err(ExportError::StaleGeneration {
            record: index,
            source: source.source,
            open: source.generation,
            record_generation: provenance.generation(),
        });
    }
    Ok(source)
}

/// Passes the bytes `start..end` of `event`, record `index`, to `sink`,
/// exactly as in the source, in pieces of at most the read limit; `false` if cancelled.
pub(crate) fn read_exactly(
    source: &EvidenceSource<'_>,
    index: usize,
    event: EventRef,
    (start, end): (u64, u64),
    cancel: &CancellationToken,
    mut sink: impl FnMut(&[u8]) -> Result<(), ExportError>,
) -> Result<bool, ExportError> {
    let piece = source.reader.limits().max_read_len() as u64;
    let mut buffer = Vec::new();
    let mut at = start;
    while at < end {
        if cancel.is_cancelled() {
            return Ok(false);
        }
        let to = at.saturating_add(piece).min(end);
        // `at < to`, so the span is valid.
        let Ok(wanted) = ByteSpan::new(ByteOffset::new(at), ByteOffset::new(to)) else {
            break;
        };
        let read = source
            .reader
            .read_span(wanted, &mut buffer)
            .map_err(|source| ExportError::Read {
                record: index,
                source,
            })?;
        if read != wanted {
            return Err(ExportError::RecordUnavailable {
                record: index,
                span: event.span(),
            });
        }
        sink(&buffer)?;
        at = to;
    }
    Ok(true)
}
