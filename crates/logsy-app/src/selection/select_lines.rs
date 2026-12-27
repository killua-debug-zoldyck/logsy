use logsy_index::{IndexError, LineLookup, LineScanner};
use logsy_model::ByteOffset;

use crate::{IndexedSource, LinePosition, Selection};

/// Selects every whole line from `from` to `to`, both included and in either
/// order, with their terminators. The anchor is on `from`'s side, so the
/// selection can be extended from there.
///
/// A last line without a terminator is selected as far as it is indexed.
/// `None` means that `scanner`'s token was cancelled. Reads as
/// [`go_to_line`](crate::go_to_line) does and belongs on a worker thread too.
///
/// # Errors
///
/// Returns [`IndexError::StaleGeneration`] if either line or the request is
/// of another generation than the index's, and the other errors of
/// [`go_to_line`](crate::go_to_line).
pub fn select_lines(
    source: &IndexedSource<'_>,
    scanner: &mut LineScanner,
    from: &LinePosition,
    to: &LinePosition,
) -> Result<Option<Selection>, IndexError> {
    let index = source.index.index(source.generation)?;
    source.index.index(from.generation)?;
    source.index.index(to.generation)?;
    let (first, last) = if from.line <= to.line {
        (from, to)
    } else {
        (to, from)
    };
    let lookup = LineLookup::new(index, source.reader);
    let end = match lookup.line_start(scanner, last.line.saturating_add(1)) {
        Ok(Some(next_line)) => next_line,
        Ok(None) => ByteOffset::new(index.indexed_bytes()),
        Err(IndexError::Cancelled) => return Ok(None),
        Err(error) => return Err(error),
    };
    let (anchor, active) = if from.line <= to.line {
        (first.offset, end)
    } else {
        (end, first.offset)
    };
    Ok(Some(Selection::new(
        source.source,
        source.generation,
        anchor,
        active,
    )))
}
