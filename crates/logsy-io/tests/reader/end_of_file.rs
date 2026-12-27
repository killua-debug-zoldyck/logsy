use logsy_model::{ByteOffset, ByteSpan};

use crate::support::{TempDir, must, open};

fn span(start: u64, end: u64) -> ByteSpan {
    must(
        ByteSpan::new(ByteOffset::new(start), ByteOffset::new(end)),
        "span",
    )
}

#[test]
fn empty_file_has_zero_length_and_reads_nothing() {
    let dir = TempDir::new("empty");
    let reader = open(&dir.file("empty.log", b""));
    let mut buf = [0_u8; 16];

    assert_eq!(reader.current_len().unwrap(), 0);
    assert_eq!(reader.read_at(ByteOffset::new(0), &mut buf).unwrap(), 0);
}

#[test]
fn reading_exactly_at_the_end_returns_zero() {
    let dir = TempDir::new("at-end");
    let reader = open(&dir.file("f.log", b"abcdef"));
    let mut buf = [0_u8; 4];

    assert_eq!(reader.read_at(ByteOffset::new(6), &mut buf).unwrap(), 0);
}

#[test]
fn reading_far_beyond_the_end_returns_zero() {
    let dir = TempDir::new("beyond");
    let reader = open(&dir.file("f.log", b"abcdef"));
    let mut buf = [0_u8; 4];

    assert_eq!(
        reader.read_at(ByteOffset::new(1 << 40), &mut buf).unwrap(),
        0
    );
    assert_eq!(
        reader.read_at(ByteOffset::new(u64::MAX), &mut buf).unwrap(),
        0
    );
}

#[test]
fn a_read_straddling_the_end_returns_the_remaining_bytes() {
    let dir = TempDir::new("straddle");
    let reader = open(&dir.file("f.log", b"abcdef"));
    let mut buf = [0xAA_u8; 4];

    let read = reader.read_at(ByteOffset::new(4), &mut buf).unwrap();

    assert_eq!(read, 2);
    assert_eq!(&buf[..2], b"ef");
    assert_eq!(
        &buf[2..],
        &[0xAA, 0xAA],
        "bytes past the read are untouched"
    );
}

#[test]
fn an_empty_buffer_reads_nothing() {
    let dir = TempDir::new("empty-buf");
    let reader = open(&dir.file("f.log", b"abc"));

    assert_eq!(reader.read_at(ByteOffset::new(0), &mut []).unwrap(), 0);
}

#[test]
fn a_span_past_the_end_is_shortened_to_the_end() {
    let dir = TempDir::new("span-end");
    let reader = open(&dir.file("f.log", b"abcdef"));
    let mut out = Vec::new();

    let read = reader.read_span(span(3, 100), &mut out).unwrap();

    assert_eq!(read, span(3, 6));
    assert_eq!(out, b"def");
}

#[test]
fn a_span_starting_after_the_end_reads_an_empty_span() {
    let dir = TempDir::new("span-after");
    let reader = open(&dir.file("f.log", b"abcdef"));
    let mut out = b"old".to_vec();

    let read = reader.read_span(span(10, 20), &mut out).unwrap();

    assert_eq!(read, span(10, 10));
    assert!(out.is_empty());
}

#[test]
fn an_empty_span_reads_nothing() {
    let dir = TempDir::new("span-empty");
    let reader = open(&dir.file("f.log", b"abcdef"));
    let mut out = Vec::new();

    assert_eq!(reader.read_span(span(2, 2), &mut out).unwrap(), span(2, 2));
    assert!(out.is_empty());
}
