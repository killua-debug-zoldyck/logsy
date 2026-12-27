use logsy_io::{EncodingChoice, SourceEncoding, decode, detect_source_encoding, read_text_prefix};
use logsy_model::ByteOffset;

use crate::support::{TempDir, must, reader, span};

#[test]
fn every_reading_operation_handles_an_empty_file() {
    let dir = TempDir::new("empty");
    let path = dir.file("empty.log", b"");
    let reader = reader(&path);

    assert_eq!(must(reader.current_len(), "len"), 0);
    let resolved = must(
        detect_source_encoding(&reader, EncodingChoice::Detect),
        "detect",
    );
    assert_eq!(resolved.encoding, SourceEncoding::Utf8);
    let prefix = must(
        read_text_prefix(&reader, span(0, 0), SourceEncoding::Utf8, 1024),
        "prefix",
    );
    assert!(!prefix.truncated);
    assert_eq!(prefix.text.text(), "");
    let past_end = must(
        read_text_prefix(&reader, span(0, 100), SourceEncoding::Utf8, 1024),
        "past end",
    );
    assert_eq!(past_end.read, span(0, 0));
    assert!(
        !past_end.truncated,
        "nothing exists past the end to be cut off"
    );
    assert_eq!(
        decode(SourceEncoding::Utf16Be, b"", ByteOffset::new(0)).text(),
        ""
    );
}

#[test]
fn a_file_holding_only_a_byte_order_mark_has_no_text() {
    let dir = TempDir::new("bom-only");
    let path = dir.file("bom.log", b"\xFF\xFE");
    let reader = reader(&path);

    let resolved = must(
        detect_source_encoding(&reader, EncodingChoice::Detect),
        "detect",
    );
    let prefix = must(
        read_text_prefix(
            &reader,
            span(resolved.content_start.get(), 2),
            resolved.encoding,
            1024,
        ),
        "prefix",
    );

    assert_eq!(resolved.encoding, SourceEncoding::Utf16Le);
    assert_eq!(prefix.text.text(), "");
}
