use std::ops::Range;

use logsy_model::{ByteOffset, ByteSpan};

use crate::{DecodedText, SourceEncoding, decode};

/// Text of source bytes: borrowed from them when they need no decoding, else
/// decoded with an offset map.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CowText<'a> {
    /// Valid UTF-8, used as it is.
    Borrowed {
        /// The source bytes as text.
        text: &'a str,
        /// The source offset of the first byte.
        origin: ByteOffset,
    },
    /// Anything else, decoded as [`decode`] does.
    Decoded(DecodedText),
}

impl CowText<'_> {
    /// The text. Invalid input appears as U+FFFD.
    pub fn text(&self) -> &str {
        match self {
            Self::Borrowed { text, .. } => text,
            Self::Decoded(decoded) => decoded.text(),
        }
    }

    /// The source bytes that produced the text in `text_range`, exactly as
    /// [`OffsetMap::source_span`](crate::OffsetMap::source_span) gives them.
    pub fn source_span(&self, text_range: Range<usize>) -> Option<ByteSpan> {
        match self {
            Self::Borrowed { text, origin } => {
                // Valid UTF-8 maps byte for byte, so a text position is the
                // distance from the origin.
                let end = if text_range.end <= text_range.start {
                    text_range.start
                } else {
                    text_range.end
                };
                if end > text.len() {
                    return None;
                }
                let at = |position: usize| origin.get().checked_add(position as u64);
                let start = ByteOffset::new(at(text_range.start)?);
                ByteSpan::new(start, ByteOffset::new(at(end)?)).ok()
            }
            Self::Decoded(decoded) => decoded.map().source_span(text_range),
        }
    }
}

/// Like [`decode`], but borrows `bytes` instead of copying them when they
/// are UTF-8 and valid: the text and every source span are the same as
/// [`decode`]'s, without a new `String` or [`OffsetMap`](crate::OffsetMap).
/// Search uses it for every line, so a clean UTF-8 log costs one validation
/// per line instead of a copy.
pub fn decode_borrowed(encoding: SourceEncoding, bytes: &[u8], origin: ByteOffset) -> CowText<'_> {
    if encoding == SourceEncoding::Utf8
        && let Ok(text) = std::str::from_utf8(bytes)
    {
        return CowText::Borrowed { text, origin };
    }
    CowText::Decoded(decode(encoding, bytes, origin))
}
