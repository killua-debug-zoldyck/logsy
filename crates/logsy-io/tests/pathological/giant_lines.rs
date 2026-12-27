use logsy_io::{SourceEncoding, read_text_prefix};

use crate::support::{TempDir, must, reader, span};

const MIB: usize = 1024 * 1024;

#[test]
fn a_prefix_of_a_giant_line_is_bounded_and_flagged_truncated() {
    let dir = TempDir::new("giant");
    let line = vec![b'x'; 20 * MIB];
    let path = dir.file("giant.log", &line);
    let reader = reader(&path);

    let prefix = must(
        read_text_prefix(
            &reader,
            span(0, line.len() as u64),
            SourceEncoding::Utf8,
            64 * 1024,
        ),
        "prefix",
    );

    assert!(prefix.truncated);
    assert_eq!(prefix.read, span(0, 64 * 1024));
    assert_eq!(prefix.text.text().len(), 64 * 1024);
    assert!(prefix.text.text().bytes().all(|byte| byte == b'x'));
}

#[test]
fn a_span_shorter_than_the_limit_is_read_whole() {
    let dir = TempDir::new("short");
    let path = dir.file("f.log", b"hello world");
    let reader = reader(&path);

    let prefix = must(
        read_text_prefix(&reader, span(6, 11), SourceEncoding::Utf8, 100),
        "prefix",
    );

    assert!(!prefix.truncated);
    assert_eq!(prefix.read, span(6, 11));
    assert_eq!(prefix.text.text(), "world");
}

#[test]
fn a_utf8_prefix_never_ends_inside_a_character() {
    let dir = TempDir::new("utf8-cut");
    // "aé東😀": 1 + 2 + 3 + 4 bytes.
    let text = "aé東😀";
    let path = dir.file("f.log", text.as_bytes());
    let reader = reader(&path);
    let whole = span(0, text.len() as u64);

    for (limit, expected) in [
        (1, "a"),
        (2, "a"),
        (3, "aé"),
        (5, "aé"),
        (6, "aé東"),
        (9, "aé東"),
        (10, "aé東😀"),
    ] {
        let prefix = must(
            read_text_prefix(&reader, whole, SourceEncoding::Utf8, limit),
            "prefix",
        );
        assert_eq!(prefix.text.text(), expected, "limit {limit}");
        assert_eq!(prefix.read.len(), expected.len() as u64, "limit {limit}");
        assert!(!prefix.text.text().contains('\u{FFFD}'));
    }
}

#[test]
fn a_utf16_prefix_never_splits_a_code_unit_or_surrogate_pair() {
    let dir = TempDir::new("utf16-cut");
    let text = "ab😀c";
    let bytes: Vec<u8> = text.encode_utf16().flat_map(u16::to_le_bytes).collect();
    let path = dir.file("f.log", &bytes);
    let reader = reader(&path);
    let whole = span(0, bytes.len() as u64);

    for (limit, expected) in [
        (3, "a"),
        (4, "ab"),
        (5, "ab"),
        (6, "ab"),
        (7, "ab"),
        (8, "ab😀"),
        (10, "ab😀c"),
    ] {
        let prefix = must(
            read_text_prefix(&reader, whole, SourceEncoding::Utf16Le, limit),
            "prefix",
        );
        assert_eq!(prefix.text.text(), expected, "limit {limit}");
        assert!(!prefix.text.text().contains('\u{FFFD}'));
    }
}

#[test]
fn invalid_bytes_at_the_end_of_a_whole_span_are_still_shown() {
    let dir = TempDir::new("invalid-tail");
    let path = dir.file("f.log", b"ok\xE6\x9D");
    let reader = reader(&path);

    let prefix = must(
        read_text_prefix(&reader, span(0, 4), SourceEncoding::Utf8, 100),
        "prefix",
    );

    assert!(!prefix.truncated);
    assert_eq!(
        prefix.text.text(),
        "ok\u{FFFD}",
        "not trimmed: the span really ends there"
    );
}

#[test]
fn a_limit_above_the_read_limit_is_rejected() {
    let dir = TempDir::new("over-limit");
    let path = dir.file("f.log", b"abc");
    let reader = reader(&path);

    let result = read_text_prefix(&reader, span(0, 3), SourceEncoding::Utf8, usize::MAX);

    assert!(
        matches!(result, Err(logsy_io::ReadError::ReadTooLarge { .. })),
        "got {result:?}"
    );
}
