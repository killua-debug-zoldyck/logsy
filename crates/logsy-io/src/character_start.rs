use logsy_model::ByteOffset;

use crate::{PositionedReader, ReadError, ResolvedEncoding, SourceEncoding};

/// The longest UTF-8 character, in bytes.
const LONGEST_UTF8: usize = 4;
/// Bytes looked at around an offset: as many as a character may have before
/// it and from it on.
const WINDOW: usize = 2 * LONGEST_UTF8 - 1;

/// The first byte of the character that contains source byte `offset`, so
/// that a position typed by the user never stands inside one.
///
/// Characters are split exactly as [`decode`](crate::decode) splits them: an
/// invalid sequence that decodes to one U+FFFD counts as one character. An
/// offset inside the byte order mark maps to the content start, and one at
/// or past the end to the end (or the content start, if that is later). Reads
/// at most seven bytes.
///
/// # Errors
///
/// Returns the [`ReadError`] if the bytes around `offset` cannot be read.
pub fn character_start_at(
    reader: &PositionedReader,
    encoding: ResolvedEncoding,
    offset: ByteOffset,
) -> Result<ByteOffset, ReadError> {
    let content_start = encoding.content_start.get();
    let end = reader.current_len()?.max(content_start);
    let offset = offset.get().max(content_start);
    if offset >= end {
        return Ok(ByteOffset::new(end));
    }
    let before = (offset - content_start).min(LONGEST_UTF8 as u64 - 1);
    let start = match encoding.encoding {
        SourceEncoding::Utf8 => {
            let (window, len) = read_window(reader, offset - before)?;
            // At most 3, so it fits.
            offset - utf8_bytes_before(&window[..len], before as usize)
        }
        SourceEncoding::Utf16Le => utf16_start(reader, content_start, offset, u16::from_le_bytes)?,
        SourceEncoding::Utf16Be => utf16_start(reader, content_start, offset, u16::from_be_bytes)?,
    };
    Ok(ByteOffset::new(start))
}

/// How many bytes of the character containing `window[at]` come before it.
fn utf8_bytes_before(window: &[u8], at: usize) -> u64 {
    let is_continuation = |byte: &u8| byte & 0b1100_0000 == 0b1000_0000;
    let Some(lead) = window
        .get(..=at)
        .and_then(|upto| upto.iter().rposition(|byte| !is_continuation(byte)))
    else {
        // Past the end, or only stray continuation bytes before it.
        return 0;
    };
    // The decoder's own splitting says how far the sequence from `lead` runs.
    let covered = window[lead..].utf8_chunks().next().map_or(0, |chunk| {
        chunk
            .valid()
            .chars()
            .next()
            .map_or(chunk.invalid().len(), char::len_utf8)
    });
    let before = at - lead;
    if covered > before { before as u64 } else { 0 }
}

/// The start of the code unit containing `offset`, or of the surrogate pair
/// it ends.
fn utf16_start(
    reader: &PositionedReader,
    content_start: u64,
    offset: u64,
    unit: fn([u8; 2]) -> u16,
) -> Result<u64, ReadError> {
    let aligned = offset - (offset - content_start) % 2;
    if aligned < content_start + 2 {
        return Ok(aligned);
    }
    let (window, len) = read_window(reader, aligned - 2)?;
    let is_pair = matches!(
        window[..len],
        [a, b, c, d, ..]
            if (0xD800..=0xDBFF).contains(&unit([a, b]))
                && (0xDC00..=0xDFFF).contains(&unit([c, d]))
    );
    Ok(if is_pair { aligned - 2 } else { aligned })
}

/// The bytes at `start`, read in pieces within the read limit, and how many
/// there are before the end of the source.
fn read_window(reader: &PositionedReader, start: u64) -> Result<([u8; WINDOW], usize), ReadError> {
    let mut window = [0; WINDOW];
    let mut len = 0;
    for piece in window.chunks_mut(reader.limits().max_read_len()) {
        let read = reader.read_at(ByteOffset::new(start + len as u64), piece)?;
        len += read;
        if read < piece.len() {
            break;
        }
    }
    Ok((window, len))
}
