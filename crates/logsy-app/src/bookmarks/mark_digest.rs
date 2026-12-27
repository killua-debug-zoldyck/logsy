use logsy_index::{BoundarySearch, IndexError, LineScanner};
use logsy_io::{ByteDigest, PositionedReader, ResolvedEncoding};
use logsy_model::{ByteOffset, ByteSpan};

use crate::Marked;

/// Most bytes of a bookmark that its digest covers. Stored digests depend on
/// it only through their own length, so it may change.
const DIGEST_LEN: u64 = 1_024;

/// The digest of the first bytes that `marked` marks, at most 1 KiB, as
/// evidence for a later session that they are still the same. It never holds
/// the bytes.
///
/// A line is covered with its terminator, or as far as it is written.
/// `None` if the bytes are not there. Hand the digest to
/// [`Bookmarks::evidence_taken`](crate::Bookmarks::evidence_taken). It reads
/// the source, so it belongs on a worker thread.
///
/// # Errors
///
/// Returns the [`IndexError`] if the source cannot be read.
pub fn mark_digest(
    reader: &PositionedReader,
    encoding: ResolvedEncoding,
    marked: Marked,
) -> Result<Option<ByteDigest>, IndexError> {
    let (start, end) = match marked {
        Marked::Event(event) => (event.span().start(), event.span().end()),
        Marked::Line(line) => {
            let len = reader.current_len()?;
            if line.offset.get() >= len {
                return Ok(None);
            }
            let chunk = reader.limits().max_read_len().min(DIGEST_LEN as usize);
            let found = LineScanner::new(chunk)?.next_line_start(
                reader,
                encoding,
                line.offset,
                DIGEST_LEN,
            )?;
            let end = match found {
                BoundarySearch::Found(next_line) => next_line,
                BoundarySearch::EndOfSource | BoundarySearch::BeyondScanLimit => {
                    ByteOffset::new(len)
                }
            };
            (line.offset, end)
        }
    };
    let capped = end.min(ByteOffset::new(start.get().saturating_add(DIGEST_LEN)));
    // A mark's end is never before its start.
    let span =
        ByteSpan::new(start, capped).map_err(|_| IndexError::SourceChanged { offset: start })?;
    Ok(ByteDigest::of(reader, span)?)
}
