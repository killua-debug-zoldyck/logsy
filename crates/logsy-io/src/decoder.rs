use logsy_model::ByteOffset;

use crate::{OffsetMap, SourceEncoding};

/// Text bytes of U+FFFD REPLACEMENT CHARACTER in UTF-8.
const REPLACEMENT_LEN: u8 = 3;

/// Text decoded from source bytes, with the map back to those bytes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DecodedText {
    text: String,
    map: OffsetMap,
    replaced: u64,
}

impl DecodedText {
    /// The decoded text. Invalid input appears as U+FFFD.
    pub fn text(&self) -> &str {
        &self.text
    }

    /// The map from text positions to source byte offsets.
    pub fn map(&self) -> &OffsetMap {
        &self.map
    }

    /// How many invalid sequences were replaced by U+FFFD. A U+FFFD that the
    /// source itself contains is not counted.
    pub fn replaced(&self) -> u64 {
        self.replaced
    }
}

/// Decodes `bytes`, which start at source offset `origin`, from `encoding`
/// to UTF-8 text with an [`OffsetMap`] back to the original bytes.
///
/// Decoding never fails. Each invalid UTF-8 sequence (as split by
/// [`std::str::Utf8Chunks`]), each unpaired UTF-16 surrogate and a trailing odd
/// byte in UTF-16 becomes one U+FFFD that maps to exactly the bytes it
/// replaced. Decode whole lines or other spans that start and end on
/// character boundaries: a span cut inside a character decodes its pieces as
/// replacements.
pub fn decode(encoding: SourceEncoding, bytes: &[u8], origin: ByteOffset) -> DecodedText {
    let mut decoded = DecodedText {
        text: String::with_capacity(bytes.len()),
        map: OffsetMap::new(origin),
        replaced: 0,
    };
    match encoding {
        SourceEncoding::Utf8 => decode_utf8(bytes, &mut decoded),
        SourceEncoding::Utf16Le => decode_utf16(bytes, u16::from_le_bytes, &mut decoded),
        SourceEncoding::Utf16Be => decode_utf16(bytes, u16::from_be_bytes, &mut decoded),
    }
    decoded
}

fn decode_utf8(bytes: &[u8], decoded: &mut DecodedText) {
    for chunk in bytes.utf8_chunks() {
        let valid = chunk.valid();
        decoded.text.push_str(valid);
        if !valid.is_empty() {
            // Valid UTF-8 is copied byte for byte.
            decoded.map.push(1, 1, valid.len());
        }
        let invalid = chunk.invalid();
        if !invalid.is_empty() {
            // `Utf8Chunks` yields at most 3 invalid bytes per chunk.
            replace(decoded, invalid.len() as u8);
        }
    }
}

fn decode_utf16(bytes: &[u8], unit: fn([u8; 2]) -> u16, decoded: &mut DecodedText) {
    let (pairs, odd_tail) = bytes.as_chunks::<2>();
    let units = pairs.iter().map(|pair| unit(*pair));
    for result in char::decode_utf16(units) {
        match result {
            Ok(character) => {
                decoded.text.push(character);
                // At most 4 text bytes and 2 code units (4 source bytes).
                decoded.map.push(
                    character.len_utf8() as u8,
                    (character.len_utf16() * 2) as u8,
                    1,
                );
            }
            // An unpaired surrogate: one code unit.
            Err(_) => replace(decoded, 2),
        }
    }
    if !odd_tail.is_empty() {
        replace(decoded, 1);
    }
}

fn replace(decoded: &mut DecodedText, source_len: u8) {
    decoded.replaced += 1;
    decoded.text.push(char::REPLACEMENT_CHARACTER);
    decoded.map.push(REPLACEMENT_LEN, source_len, 1);
}
