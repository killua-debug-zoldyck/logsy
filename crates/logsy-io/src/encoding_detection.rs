use logsy_model::ByteOffset;

use crate::{EncodingChoice, PositionedReader, ReadError, SourceEncoding};

const UTF8_BOM: &[u8] = b"\xEF\xBB\xBF";
const UTF16_LE_BOM: &[u8] = b"\xFF\xFE";
const UTF16_BE_BOM: &[u8] = b"\xFE\xFF";
/// The longest byte order mark Logsy recognises.
const LONGEST_BOM: usize = 3;

/// A source's encoding and where its text starts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ResolvedEncoding {
    /// The encoding to decode with.
    pub encoding: SourceEncoding,
    /// The first byte of text: after the byte order mark, if one was skipped.
    pub content_start: ByteOffset,
    /// Whether a byte order mark for `encoding` was found and skipped.
    pub has_bom: bool,
}

/// Resolves the encoding of a source that starts with `prefix` (at least the
/// first three bytes, or the whole source if shorter).
///
/// Detection recognises the UTF-8, UTF-16 LE and UTF-16 BE byte order marks
/// and otherwise assumes UTF-8; it never guesses from content. An override
/// always wins; a byte order mark is skipped only if it matches the
/// overriding encoding, and is otherwise decoded as content so that no byte
/// is hidden.
pub fn resolve_encoding(choice: EncodingChoice, prefix: &[u8]) -> ResolvedEncoding {
    let marked = byte_order_mark(prefix);
    let (encoding, bom_len) = match (choice, marked) {
        (EncodingChoice::Detect, Some((encoding, len))) => (encoding, len),
        (EncodingChoice::Detect, None) => (SourceEncoding::Utf8, 0),
        (EncodingChoice::Override(chosen), Some((encoding, len))) if chosen == encoding => {
            (chosen, len)
        }
        (EncodingChoice::Override(chosen), _) => (chosen, 0),
    };
    ResolvedEncoding {
        encoding,
        content_start: ByteOffset::new(bom_len as u64),
        has_bom: bom_len > 0,
    }
}

/// Reads the start of `reader`'s source and resolves its encoding with
/// [`resolve_encoding`].
///
/// # Errors
///
/// Returns the [`ReadError`] if the first bytes cannot be read.
pub fn detect_source_encoding(
    reader: &PositionedReader,
    choice: EncodingChoice,
) -> Result<ResolvedEncoding, ReadError> {
    let mut prefix = [0_u8; LONGEST_BOM];
    let read = reader.read_at(ByteOffset::new(0), &mut prefix)?;
    Ok(resolve_encoding(choice, &prefix[..read]))
}

fn byte_order_mark(prefix: &[u8]) -> Option<(SourceEncoding, usize)> {
    [
        (UTF8_BOM, SourceEncoding::Utf8),
        (UTF16_LE_BOM, SourceEncoding::Utf16Le),
        (UTF16_BE_BOM, SourceEncoding::Utf16Be),
    ]
    .into_iter()
    .find(|(mark, _)| prefix.starts_with(mark))
    .map(|(mark, encoding)| (encoding, mark.len()))
}
