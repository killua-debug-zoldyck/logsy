use std::ops::Range;

use logsy_io::{
    PositionedReader, ReadError, ResolvedEncoding, character_start_at, read_text_prefix,
};
use logsy_model::{ByteOffset, ByteSpan};
use logsy_search::SearchMatch;

use crate::ResultTextLimit;

/// The text of one result in a list: its line, or the part around the match
/// if the line is long.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResultText {
    /// The text. Invalid bytes appear as U+FFFD. It can hold any other
    /// character, control characters included.
    pub text: String,
    /// Where the match is in `text`, as far as it is there.
    pub matched: Range<usize>,
    /// Whether the line begins before `text`.
    pub cut_before: bool,
    /// Whether the line goes on after `text`.
    pub cut_after: bool,
}

/// Reads the text of `found`, at most `limit` bytes of it.
///
/// # Errors
///
/// Returns the [`ReadError`] if the bytes cannot be read.
pub(crate) fn read_result_text(
    reader: &PositionedReader,
    encoding: ResolvedEncoding,
    found: &SearchMatch,
    limit: ResultTextLimit,
) -> Result<ResultText, ReadError> {
    let limit = limit.get().min(reader.limits().max_read_len());
    let (line, matched) = (found.line, found.matched);
    let before = matched.start().get() - line.start().get();
    // Some of the text before a match far into the line, so that it can be
    // understood.
    let lead = limit as u64 / 4;
    let start = if before + matched.len().min(lead) <= limit as u64 {
        line.start()
    } else {
        // The match starts far behind this: at most a quarter is before it.
        let near = ByteOffset::new(matched.start().get() - lead);
        character_start_at(reader, encoding, near)?
    };
    let span = ByteSpan::new(start, line.end())?;
    let prefix = read_text_prefix(reader, span, encoding.encoding, limit)?;
    let text = prefix.text.text().to_owned();
    let map = prefix.text.map();
    let place = |offset| {
        map.text_offset(offset)
            .unwrap_or(text.len())
            .min(text.len())
    };
    Ok(ResultText {
        matched: place(matched.start())..place(matched.end()),
        cut_before: start > line.start(),
        cut_after: prefix.truncated,
        text,
    })
}
