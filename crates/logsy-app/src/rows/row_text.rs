use logsy_index::{BoundarySearch, IndexError, LineScanner};
use logsy_io::{DecodedText, PositionedReader, ResolvedEncoding, SourceEncoding, read_text_prefix};
use logsy_model::{ByteOffset, ByteSpan};
use logsy_parser::{LevelSearchLimit, find_level};

use super::row::text_cost;
use crate::{Row, RowEnd};

/// How far to look for the end of a line before showing the row without it.
const QUICK_SCAN: u64 = 1024 * 1024;

/// Bounds of one row.
#[derive(Clone, Copy)]
pub(super) struct RowBounds {
    pub(super) text_bytes: usize,
    pub(super) memory: usize,
    pub(super) level_search: LevelSearchLimit,
}

/// Bytes of a code unit, and so of a line feed.
pub(super) fn unit_len(encoding: ResolvedEncoding) -> u64 {
    match encoding.encoding {
        SourceEncoding::Utf8 => 1,
        SourceEncoding::Utf16Le | SourceEncoding::Utf16Be => 2,
    }
}

/// Reads the row that starts at `start`. The end of a very long line stays
/// [`RowEnd::Unknown`]; [`find_end`] looks for it without a limit.
pub(super) fn read_row(
    reader: &PositionedReader,
    encoding: ResolvedEncoding,
    scanner: &mut LineScanner,
    start: ByteOffset,
    bounds: RowBounds,
) -> Result<Row, IndexError> {
    let end = match scanner.next_line_start(reader, encoding, start, QUICK_SCAN)? {
        BoundarySearch::Found(next) => RowEnd::NextLine(next),
        BoundarySearch::EndOfSource => {
            RowEnd::EndOfSource(ByteOffset::new(reader.current_len()?.max(start.get())))
        }
        BoundarySearch::BeyondScanLimit => RowEnd::Unknown,
    };
    let stop = match end {
        RowEnd::NextLine(stop) | RowEnd::EndOfSource(stop) => stop,
        RowEnd::Unknown => ByteOffset::new(start.get().saturating_add(QUICK_SCAN)),
    };
    let span = span(start, stop)?;
    let mut max_bytes = bounds.text_bytes.min(reader.limits().max_read_len());
    let prefix = loop {
        let prefix = read_text_prefix(reader, span, encoding.encoding, max_bytes)?;
        // Hostile bytes can need far more memory than text; show less then.
        if text_cost(&prefix.text) <= bounds.memory || max_bytes <= 1 {
            break prefix;
        }
        max_bytes = (max_bytes / 2).max(1);
    };
    let mut shown = prefix.text.text().len();
    let mut cut_off = prefix.truncated || end == RowEnd::Unknown;
    if let RowEnd::NextLine(next) = end {
        let terminator = if prefix.truncated {
            rest_if_terminator(reader, encoding, prefix.read.end(), next)?
        } else {
            Some(String::new())
        };
        if let Some(terminator) = terminator {
            cut_off = false;
            shown = len_without_terminator(&prefix.text, &terminator);
        }
    }
    let text = prefix.text.text().get(..shown).unwrap_or_default();
    // A word at the place where the text is cut off can go on behind it.
    let level = find_level(text, bounds.level_search)
        .filter(|level| !cut_off || level.range.end < text.len());
    Ok(Row {
        start,
        line: None,
        text: prefix.text,
        shown,
        cut_off,
        end,
        level,
    })
}

/// Looks for the end of a line that [`read_row`] did not find, however far it
/// is. It takes as long as reading the line; `scanner` can be cancelled.
pub(super) fn find_end(
    reader: &PositionedReader,
    encoding: ResolvedEncoding,
    scanner: &mut LineScanner,
    start: ByteOffset,
) -> Result<RowEnd, IndexError> {
    // Nothing ends before: `read_row` looked there.
    let from = ByteOffset::new(start.get().saturating_add(QUICK_SCAN - unit_len(encoding)));
    Ok(
        match scanner.next_line_start(reader, encoding, from, u64::MAX)? {
            BoundarySearch::Found(next) => RowEnd::NextLine(next),
            BoundarySearch::EndOfSource | BoundarySearch::BeyondScanLimit => {
                RowEnd::EndOfSource(ByteOffset::new(reader.current_len()?))
            }
        },
    )
}

/// The bytes from `from` to `next` as text, if they are nothing but the rest
/// of the line's terminator: then the line is not cut off.
fn rest_if_terminator(
    reader: &PositionedReader,
    encoding: ResolvedEncoding,
    from: ByteOffset,
    next: ByteOffset,
) -> Result<Option<String>, IndexError> {
    let longest = 2 * unit_len(encoding);
    if next.get() - from.get() > longest {
        return Ok(None);
    }
    let rest = read_text_prefix(
        reader,
        span(from, next)?,
        encoding.encoding,
        longest as usize,
    )?;
    let text = rest.text.text();
    Ok(matches!(text, "\n" | "\r\n").then(|| text.to_owned()))
}

/// Length of `text` without an LF or CRLF at its end, of which `rest` follows
/// after the text.
fn len_without_terminator(text: &DecodedText, rest: &str) -> usize {
    let text = text.text();
    match rest {
        "\r\n" => text.len(),
        "\n" => text.strip_suffix('\r').unwrap_or(text).len(),
        _ => {
            let line = text.strip_suffix('\n').unwrap_or(text);
            line.strip_suffix('\r').unwrap_or(line).len()
        }
    }
}

/// A span of a source that did not change; if it did, its ends can be out of
/// order.
fn span(start: ByteOffset, end: ByteOffset) -> Result<ByteSpan, IndexError> {
    ByteSpan::new(start, end).map_err(|_| IndexError::SourceChanged { offset: end })
}
