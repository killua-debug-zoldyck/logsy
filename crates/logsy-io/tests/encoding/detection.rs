use logsy_io::{
    EncodingChoice, PositionedReader, ReadLimits, SourceEncoding, detect_source_encoding,
    resolve_encoding,
};
use logsy_model::ByteOffset;

use crate::support::{TempDir, must};

fn detect(prefix: &[u8]) -> (SourceEncoding, u64, bool) {
    let resolved = resolve_encoding(EncodingChoice::Detect, prefix);
    (
        resolved.encoding,
        resolved.content_start.get(),
        resolved.has_bom,
    )
}

#[test]
fn byte_order_marks_select_the_encoding_and_are_skipped() {
    assert_eq!(detect(b"\xEF\xBB\xBFtext"), (SourceEncoding::Utf8, 3, true));
    assert_eq!(detect(b"\xFF\xFEt\x00"), (SourceEncoding::Utf16Le, 2, true));
    assert_eq!(detect(b"\xFE\xFF\x00t"), (SourceEncoding::Utf16Be, 2, true));
}

#[test]
fn without_a_byte_order_mark_the_source_is_utf8() {
    assert_eq!(detect(b"plain"), (SourceEncoding::Utf8, 0, false));
    assert_eq!(
        detect(b"t\x00e\x00"),
        (SourceEncoding::Utf8, 0, false),
        "no guessing without a BOM"
    );
}

#[test]
fn prefixes_shorter_than_a_byte_order_mark_are_utf8() {
    assert_eq!(detect(b""), (SourceEncoding::Utf8, 0, false));
    assert_eq!(detect(b"\xEF"), (SourceEncoding::Utf8, 0, false));
    assert_eq!(detect(b"\xEF\xBB"), (SourceEncoding::Utf8, 0, false));
    assert_eq!(detect(b"\xFF"), (SourceEncoding::Utf8, 0, false));
}

#[test]
fn an_override_replaces_detection() {
    let resolved = resolve_encoding(
        EncodingChoice::Override(SourceEncoding::Utf16Le),
        b"t\x00e\x00",
    );

    assert_eq!(resolved.encoding, SourceEncoding::Utf16Le);
    assert_eq!(resolved.content_start, ByteOffset::new(0));
    assert!(!resolved.has_bom);
}

#[test]
fn an_override_skips_a_matching_byte_order_mark() {
    let resolved = resolve_encoding(
        EncodingChoice::Override(SourceEncoding::Utf16Be),
        b"\xFE\xFF\x00t",
    );

    assert_eq!(resolved.content_start, ByteOffset::new(2));
    assert!(resolved.has_bom);
}

#[test]
fn an_override_keeps_a_different_byte_order_mark_as_content() {
    let resolved = resolve_encoding(
        EncodingChoice::Override(SourceEncoding::Utf8),
        b"\xFF\xFEt\x00",
    );

    assert_eq!(resolved.encoding, SourceEncoding::Utf8);
    assert_eq!(resolved.content_start, ByteOffset::new(0));
    assert!(!resolved.has_bom);
}

#[test]
fn detection_reads_the_start_of_a_source() {
    let dir = TempDir::new("detect");
    let path = dir.file("f.log", b"\xFF\xFEh\x00i\x00");
    let reader = must(PositionedReader::open(&path, ReadLimits::default()), "open");

    let resolved = must(
        detect_source_encoding(&reader, EncodingChoice::Detect),
        "detect",
    );

    assert_eq!(resolved.encoding, SourceEncoding::Utf16Le);
    assert_eq!(resolved.content_start, ByteOffset::new(2));
    let empty = dir.file("empty.log", b"");
    let reader = must(
        PositionedReader::open(&empty, ReadLimits::default()),
        "open empty",
    );
    let resolved = must(
        detect_source_encoding(&reader, EncodingChoice::default()),
        "detect empty",
    );
    assert_eq!(resolved.encoding, SourceEncoding::Utf8);
}
