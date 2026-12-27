//! Decoding without a copy: valid UTF-8 is borrowed as it is, and every
//! other input gives exactly what `decode` gives.

use logsy_io::{CowText, SourceEncoding, decode, decode_borrowed};
use logsy_model::ByteOffset;

use crate::support::{utf16be, utf16le};

const ORIGIN: u64 = 1_000;

/// Inputs of every kind, with the encoding they are read in.
fn inputs() -> Vec<(SourceEncoding, Vec<u8>)> {
    let mut inputs = Vec::new();
    for text in [
        "",
        "a",
        "plain ascii",
        "Zürich 東京 😀 ok",
        "\u{FFFD} in the source",
    ] {
        inputs.push((SourceEncoding::Utf8, text.as_bytes().to_vec()));
        inputs.push((SourceEncoding::Utf16Le, utf16le(text)));
        inputs.push((SourceEncoding::Utf16Be, utf16be(text)));
    }
    for invalid in [
        &b"ab\xFFcd\xC3(e"[..],
        b"\xFF",
        b"Z\xC3",
        b"\xE6\x9D",
        b"ok\xF0\x9F\x98",
        b"\xED\xA0\x80 surrogate",
    ] {
        inputs.push((SourceEncoding::Utf8, invalid.to_vec()));
    }
    inputs.push((SourceEncoding::Utf16Le, vec![b'a', 0, b'b']));
    inputs.push((SourceEncoding::Utf16Be, vec![0xD8, 0x00, 0, b'x']));
    inputs
}

/// Whether `borrowed` gives the text of `decode` and the same source span for
/// every text range, including empty, reversed and out-of-range ones.
fn assert_same_as_decode(encoding: SourceEncoding, bytes: &[u8]) {
    let origin = ByteOffset::new(ORIGIN);
    let decoded = decode(encoding, bytes, origin);
    let borrowed = decode_borrowed(encoding, bytes, origin);
    assert_eq!(borrowed.text(), decoded.text(), "{encoding:?} {bytes:?}");
    let len = decoded.text().len();
    for start in 0..=len + 1 {
        for end in 0..=len + 1 {
            assert_eq!(
                borrowed.source_span(start..end),
                decoded.map().source_span(start..end),
                "{encoding:?} {bytes:?} {start}..{end}"
            );
        }
    }
}

#[test]
fn every_input_gives_the_text_and_spans_that_decode_gives() {
    for (encoding, bytes) in inputs() {
        assert_same_as_decode(encoding, &bytes);
    }
}

#[test]
fn only_valid_utf8_is_borrowed() {
    for (encoding, bytes) in inputs() {
        let borrowed = decode_borrowed(encoding, &bytes, ByteOffset::new(0));
        let valid = std::str::from_utf8(&bytes).is_ok();
        assert_eq!(
            matches!(borrowed, CowText::Borrowed { .. }),
            encoding == SourceEncoding::Utf8 && valid,
            "{encoding:?} {bytes:?}"
        );
    }
}

#[test]
fn borrowed_text_is_the_source_bytes_themselves() {
    let bytes = "Zürich 東京".as_bytes();
    let borrowed = decode_borrowed(SourceEncoding::Utf8, bytes, ByteOffset::new(0));
    assert_eq!(borrowed.text().as_ptr(), bytes.as_ptr());
}

#[test]
fn spans_near_the_end_of_the_address_range_are_not_mapped_past_it() {
    let origin = ByteOffset::new(u64::MAX - 2);
    for encoding in [SourceEncoding::Utf8, SourceEncoding::Utf16Le] {
        let bytes: &[u8] = if encoding == SourceEncoding::Utf8 {
            b"abcd"
        } else {
            &[b'a', 0, b'b', 0]
        };
        let decoded = decode(encoding, bytes, origin);
        let borrowed = decode_borrowed(encoding, bytes, origin);
        for end in 0..=borrowed.text().len() {
            assert_eq!(
                borrowed.source_span(0..end),
                decoded.map().source_span(0..end),
                "{encoding:?} 0..{end}"
            );
        }
    }
}
