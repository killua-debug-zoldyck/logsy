use logsy_io::SourceEncoding;
use logsy_model::ByteOffset;

use crate::support::{char_spans, decode_at_zero, span};

#[test]
fn valid_utf8_is_unchanged_and_maps_one_to_one_in_a_single_run() {
    let text = "Zürich 東京 😀 ok";
    let decoded = decode_at_zero(SourceEncoding::Utf8, text.as_bytes());

    assert_eq!(decoded.text(), text);
    assert_eq!(decoded.map().run_count(), 1);
    for offset in 0..=text.len() {
        assert_eq!(
            decoded.map().source_offset(offset),
            Some(ByteOffset::new(offset as u64))
        );
        assert_eq!(
            decoded.map().text_offset(ByteOffset::new(offset as u64)),
            Some(offset)
        );
    }
}

#[test]
fn invalid_bytes_become_replacement_characters_mapped_to_those_bytes() {
    let decoded = decode_at_zero(SourceEncoding::Utf8, b"ab\xFFcd\xC3(e");

    assert_eq!(decoded.text(), "ab\u{FFFD}cd\u{FFFD}(e");
    assert_eq!(decoded.replaced(), 2);
    let spans = char_spans(&decoded);
    assert_eq!(spans[2], ('\u{FFFD}', span(2, 3)));
    assert_eq!(spans[3], ('c', span(3, 4)));
    assert_eq!(
        spans[5],
        ('\u{FFFD}', span(5, 6)),
        "a lead byte without continuation"
    );
    assert_eq!(spans[6], ('(', span(6, 7)));
}

#[test]
fn a_truncated_sequence_at_the_end_is_one_replacement_character() {
    let decoded = decode_at_zero(SourceEncoding::Utf8, b"x\xE6\x9D");

    assert_eq!(decoded.text(), "x\u{FFFD}");
    assert_eq!(char_spans(&decoded)[1], ('\u{FFFD}', span(1, 3)));
    assert_eq!(
        decoded.map().source_offset(decoded.text().len()),
        Some(ByteOffset::new(3))
    );
}

#[test]
fn offsets_are_relative_to_the_origin() {
    let decoded = logsy_io::decode(SourceEncoding::Utf8, b"abc", ByteOffset::new(1 << 40));

    assert_eq!(
        decoded.map().source_offset(1),
        Some(ByteOffset::new((1 << 40) + 1))
    );
    assert_eq!(
        decoded.map().source_span(0..3),
        Some(span(1 << 40, (1 << 40) + 3))
    );
    assert_eq!(
        decoded.map().text_offset(ByteOffset::new(5)),
        None,
        "before the origin"
    );
}

#[test]
fn positions_outside_the_text_have_no_mapping() {
    let decoded = decode_at_zero(SourceEncoding::Utf8, b"abc");

    assert_eq!(decoded.map().source_offset(4), None);
    assert_eq!(decoded.map().source_span(2..9), None);
    assert_eq!(decoded.map().text_offset(ByteOffset::new(4)), None);
}

#[test]
fn empty_input_decodes_to_empty_text() {
    let decoded = decode_at_zero(SourceEncoding::Utf16Le, b"");

    assert_eq!(decoded.text(), "");
    assert_eq!(decoded.map().source_offset(0), Some(ByteOffset::new(0)));
    assert_eq!(decoded.map().run_count(), 0);
}
