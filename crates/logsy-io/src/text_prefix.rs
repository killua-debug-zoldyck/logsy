use logsy_model::{ByteOffset, ByteSpan};

use crate::character_boundary::complete_prefix_len;
use crate::{DecodedText, PositionedReader, ReadError, SourceEncoding, decode};

/// The start of a span, decoded, as returned by [`read_text_prefix`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TextPrefix {
    /// The decoded bytes of [`read`](Self::read).
    pub text: DecodedText,
    /// The bytes actually read and decoded, from the span's start.
    pub read: ByteSpan,
    /// Whether the source has more bytes of the span after `read`, so the
    /// view must say the text is cut off.
    pub truncated: bool,
}

/// Reads and decodes at most `max_bytes` from the start of `span`.
///
/// This is how a line far longer than any buffer, such as a single line of
/// gigabytes, is shown: memory is bounded by `max_bytes`, never by the span.
/// When the prefix is cut short, it ends on a character boundary of
/// `encoding`, so the cut never shows as U+FFFD; invalid bytes at the real
/// end of the span still do. A span reaching past the end of the source is
/// read up to the end and is not truncated.
///
/// # Errors
///
/// Returns [`ReadError::ReadTooLarge`] if `max_bytes` exceeds the reader's
/// read limit, and any error from reading.
pub fn read_text_prefix(
    reader: &PositionedReader,
    span: ByteSpan,
    encoding: SourceEncoding,
    max_bytes: usize,
) -> Result<TextPrefix, ReadError> {
    reader.limits().check(max_bytes as u64)?;
    let start = span.start();
    // Cannot overflow: at most `span.len()` past `span.start()`.
    let head_end = ByteOffset::new(start.get() + span.len().min(max_bytes as u64));
    let mut bytes = Vec::new();
    let read = reader.read_span(ByteSpan::new(start, head_end)?, &mut bytes)?;
    let available_end = span.end().get().min(reader.current_len()?);
    let kept = if read.end().get() < available_end {
        complete_prefix_len(encoding, &bytes)
    } else {
        bytes.len()
    };
    let read = ByteSpan::new(start, ByteOffset::new(start.get() + kept as u64))?;
    Ok(TextPrefix {
        text: decode(encoding, &bytes[..kept], start),
        read,
        truncated: read.end().get() < available_end,
    })
}
