//! Which character a byte offset falls in.

use logsy_io::{
    EncodingChoice, PositionedReader, ReadLimits, SourceEncoding, character_start_at,
    detect_source_encoding,
};
use logsy_model::ByteOffset;

use crate::support::{TempDir, must, utf16be, utf16le};

/// The character start of every offset from 0 to one past the end.
fn starts(bytes: &[u8], choice: EncodingChoice, max_read: usize) -> Vec<u64> {
    let dir = TempDir::new("character-start");
    let path = dir.file("text.log", bytes);
    let limits = must(ReadLimits::new(max_read), "limits");
    let reader = must(PositionedReader::open(&path, limits), "open");
    let detecting = must(
        PositionedReader::open(&path, ReadLimits::default()),
        "open to detect",
    );
    let encoding = must(detect_source_encoding(&detecting, choice), "detect");
    (0..=bytes.len() as u64 + 1)
        .map(|offset| {
            let start = character_start_at(&reader, encoding, ByteOffset::new(offset));
            must(start, "character start").get()
        })
        .collect()
}

fn utf8(bytes: &[u8]) -> Vec<u64> {
    starts(bytes, EncodingChoice::Detect, 1024)
}

#[test]
fn every_byte_of_a_utf8_character_maps_to_its_first() {
    // a, é (2 bytes), € (3 bytes), 😀 (4 bytes), b.
    let text = "aé€😀b";
    assert_eq!(text.len(), 11);
    assert_eq!(
        utf8(text.as_bytes()),
        [0, 1, 1, 3, 3, 3, 6, 6, 6, 6, 10, 11, 11]
    );
}

#[test]
fn a_read_limit_of_one_byte_gives_the_same_answer() {
    let text = "aé€😀b".as_bytes();
    assert_eq!(starts(text, EncodingChoice::Detect, 1), utf8(text));
}

#[test]
fn invalid_utf8_is_split_as_the_decoder_splits_it() {
    // A stray continuation byte, a cut-off €, then a letter and two more
    // strays: the cut-off € is one replacement, each stray its own.
    assert_eq!(utf8(b"\x80\xE2\x82x\x80\x80"), [0, 1, 1, 3, 4, 5, 6, 6]);
    // F0 cannot be followed by 80, so nothing here belongs together.
    assert_eq!(utf8(b"\xF0\x80\x80\x80"), [0, 1, 2, 3, 4, 4]);
}

#[test]
fn offsets_inside_the_byte_order_mark_map_to_the_first_character() {
    assert_eq!(utf8(b"\xEF\xBB\xBFab"), [3, 3, 3, 3, 4, 5, 5]);
}

#[test]
fn utf16_offsets_map_to_code_units_and_surrogate_pairs() {
    let mut little = b"\xFF\xFE".to_vec();
    little.extend(utf16le("a😀b"));
    let expected = [2, 2, 2, 2, 4, 4, 4, 4, 8, 8, 10, 10];
    assert_eq!(utf8(&little), expected);

    let mut big = b"\xFE\xFF".to_vec();
    big.extend(utf16be("a😀b"));
    assert_eq!(utf8(&big), expected);
}

#[test]
fn an_unpaired_surrogate_and_an_odd_last_byte_stand_alone() {
    // Low surrogate, then a letter, then one byte of a cut-off unit.
    let bytes = [0x00, 0xDC, b'a', 0, 0x01];
    let choice = EncodingChoice::Override(SourceEncoding::Utf16Le);
    assert_eq!(starts(&bytes, choice, 1024), [0, 0, 2, 2, 4, 5, 5]);
}

#[test]
fn a_high_surrogate_takes_only_a_low_one_with_it() {
    // An unpaired high surrogate, then a letter.
    let bytes = [0x00, 0xD8, b'a', 0];
    let choice = EncodingChoice::Override(SourceEncoding::Utf16Le);
    assert_eq!(starts(&bytes, choice, 1024), [0, 0, 2, 2, 4, 4]);
}
