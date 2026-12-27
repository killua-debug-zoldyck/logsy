use logsy_io::SourceEncoding;
use logsy_model::ByteOffset;

use crate::support::{char_spans, decode_at_zero, span, utf16be, utf16le};

const SAMPLE: &str = "INFO Zürich é 東京 😀 done\r\n";

#[test]
fn utf16_le_and_be_transcode_like_the_standard_library() {
    let units: Vec<u16> = SAMPLE.encode_utf16().collect();
    let reference = String::from_utf16(&units).unwrap();

    assert_eq!(
        decode_at_zero(SourceEncoding::Utf16Le, &utf16le(SAMPLE)).text(),
        reference
    );
    assert_eq!(
        decode_at_zero(SourceEncoding::Utf16Be, &utf16be(SAMPLE)).text(),
        reference
    );
}

#[test]
fn every_character_maps_to_its_code_units() {
    let decoded = decode_at_zero(SourceEncoding::Utf16Le, &utf16le("aé東😀"));

    assert_eq!(
        char_spans(&decoded),
        vec![
            ('a', span(0, 2)),
            ('é', span(2, 4)),
            ('東', span(4, 6)),
            ('😀', span(6, 10))
        ]
    );
    assert_eq!(
        decoded.map().source_offset(decoded.text().len()),
        Some(ByteOffset::new(10))
    );
}

#[test]
fn source_offsets_map_back_to_the_character_they_are_in() {
    let decoded = decode_at_zero(SourceEncoding::Utf16Be, &utf16be("a😀b"));

    assert_eq!(decoded.map().text_offset(ByteOffset::new(0)), Some(0));
    assert_eq!(
        decoded.map().text_offset(ByteOffset::new(1)),
        Some(0),
        "second byte of 'a'"
    );
    assert_eq!(decoded.map().text_offset(ByteOffset::new(2)), Some(1));
    assert_eq!(
        decoded.map().text_offset(ByteOffset::new(5)),
        Some(1),
        "inside the surrogate pair"
    );
    assert_eq!(decoded.map().text_offset(ByteOffset::new(6)), Some(5));
    assert_eq!(
        decoded.map().text_offset(ByteOffset::new(8)),
        Some(6),
        "end of input"
    );
}

#[test]
fn unpaired_surrogates_become_replacement_characters() {
    // 'a', lone high surrogate, 'b', lone low surrogate, high surrogate at end.
    let units: [u16; 5] = [0x61, 0xD83D, 0x62, 0xDE00, 0xD83D];
    let bytes: Vec<u8> = units.iter().flat_map(|unit| unit.to_le_bytes()).collect();

    let decoded = decode_at_zero(SourceEncoding::Utf16Le, &bytes);

    assert_eq!(decoded.text(), "a\u{FFFD}b\u{FFFD}\u{FFFD}");
    assert_eq!(
        char_spans(&decoded),
        vec![
            ('a', span(0, 2)),
            ('\u{FFFD}', span(2, 4)),
            ('b', span(4, 6)),
            ('\u{FFFD}', span(6, 8)),
            ('\u{FFFD}', span(8, 10)),
        ]
    );
}

#[test]
fn an_odd_trailing_byte_is_one_replacement_character() {
    let mut bytes = utf16le("ok");
    bytes.push(0x41);

    let decoded = decode_at_zero(SourceEncoding::Utf16Le, &bytes);

    assert_eq!(decoded.text(), "ok\u{FFFD}");
    assert_eq!(char_spans(&decoded)[2], ('\u{FFFD}', span(4, 5)));
}

#[test]
fn mostly_ascii_text_needs_few_map_runs() {
    let line = "2026-01-01 00:00:00.000 INFO  [worker-5] CorrelationId=09bc585a ProcessingTime=1062ms Payment authorised\n";
    let decoded = decode_at_zero(SourceEncoding::Utf16Le, &utf16le(&line.repeat(1000)));

    assert_eq!(
        decoded.map().run_count(),
        1,
        "one run of 1-byte characters from 2-byte units"
    );
}
