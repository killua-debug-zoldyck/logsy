use crate::SourceEncoding;

/// The length of the longest prefix of `bytes` that does not end inside a
/// character, assuming the following bytes would complete it. `bytes` must
/// start on a character boundary (for UTF-16, a code-unit boundary).
pub(crate) fn complete_prefix_len(encoding: SourceEncoding, bytes: &[u8]) -> usize {
    match encoding {
        SourceEncoding::Utf8 => utf8_complete_len(bytes),
        SourceEncoding::Utf16Le => utf16_complete_len(bytes, u16::from_le_bytes),
        SourceEncoding::Utf16Be => utf16_complete_len(bytes, u16::from_be_bytes),
    }
}

/// Drops a final UTF-8 sequence whose lead byte announces more bytes than
/// remain. Anything else, valid or not, is kept for the decoder.
fn utf8_complete_len(bytes: &[u8]) -> usize {
    let len = bytes.len();
    // A character has at most 3 continuation bytes, so its lead byte is
    // within the last 4.
    for back in 1..=len.min(4) {
        let lead_at = len - back;
        let byte = bytes[lead_at];
        if byte & 0b1100_0000 == 0b1000_0000 {
            continue;
        }
        let needed = match byte {
            0x00..=0x7F => 1,
            0xC0..=0xDF => 2,
            0xE0..=0xEF => 3,
            0xF0..=0xF7 => 4,
            _ => return len,
        };
        return if back < needed { lead_at } else { len };
    }
    len
}

/// Drops an odd final byte and a final high surrogate waiting for its pair.
fn utf16_complete_len(bytes: &[u8], unit: fn([u8; 2]) -> u16) -> usize {
    let even = bytes.len() & !1;
    match bytes.get(even.saturating_sub(2)..even) {
        Some(&[first, second]) if (0xD800..=0xDBFF).contains(&unit([first, second])) => even - 2,
        _ => even,
    }
}
