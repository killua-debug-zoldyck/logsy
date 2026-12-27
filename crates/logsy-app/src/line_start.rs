//! The start of a line, as the lists show it.

use logsy_io::{PositionedReader, ReadError, ResolvedEncoding, read_text_prefix};
use logsy_model::{ByteOffset, ByteSpan};

use crate::ResultTextLimit;

/// The start of a line, for a list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LineStart {
    /// The text. Invalid bytes appear as U+FFFD. It can hold any other
    /// character, control characters included.
    pub text: String,
    /// Whether the line goes on after it.
    pub is_cut_off: bool,
}

/// Reads the start of the line at `start`, at most `limit` bytes.
pub(crate) fn read_line_start(
    reader: &PositionedReader,
    encoding: ResolvedEncoding,
    start: ByteOffset,
    limit: ResultTextLimit,
) -> Result<LineStart, ReadError> {
    let limit = limit.get().min(reader.limits().max_read_len());
    // Longer than what is read, so that a cut is noticed.
    let end = ByteOffset::new(start.get().saturating_add(2 * limit as u64));
    let prefix = read_text_prefix(reader, ByteSpan::new(start, end)?, encoding.encoding, limit)?;
    let text = prefix.text.text();
    Ok(match text.split_once('\n') {
        Some((line, _)) => LineStart {
            text: line.strip_suffix('\r').unwrap_or(line).to_owned(),
            is_cut_off: false,
        },
        None => LineStart {
            text: text.to_owned(),
            is_cut_off: prefix.truncated,
        },
    })
}
