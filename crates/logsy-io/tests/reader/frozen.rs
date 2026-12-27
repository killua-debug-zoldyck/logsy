//! A reader fixed at the length its source had.

use std::fs;
use std::io::Write;

use logsy_io::{PositionedReader, ReadLimits};
use logsy_model::{ByteOffset, ByteSpan};

use crate::support::{TempDir, must};

#[test]
fn a_frozen_reader_never_sees_what_is_appended_later() {
    let dir = TempDir::new("frozen");
    let path = dir.path().join("app.log");
    must(fs::write(&path, b"abcdef"), "write");
    let live = must(PositionedReader::open(&path, ReadLimits::default()), "open");
    let frozen = must(live.frozen(), "freeze");
    let mut file = must(fs::OpenOptions::new().append(true).open(&path), "append");
    must(file.write_all(b"ghi"), "append");

    assert_eq!(must(frozen.current_len(), "length"), 6);
    assert_eq!(must(live.current_len(), "length"), 9);
    let mut buf = [0; 8];
    for (offset, expected) in [
        (0, &b"abcdef"[..]),
        (4, b"ef"),
        (6, b""),
        (7, b""),
        (u64::MAX, b""),
    ] {
        let read = must(frozen.read_at(ByteOffset::new(offset), &mut buf), "read");
        assert_eq!(&buf[..read], expected, "offset {offset}");
    }
    let mut out = Vec::new();
    let wanted = must(
        ByteSpan::new(ByteOffset::new(3), ByteOffset::new(9)),
        "span",
    );
    let read = must(frozen.read_span(wanted, &mut out), "read span");
    assert_eq!((out.as_slice(), read.end().get()), (&b"def"[..], 6));
    assert_eq!(
        must(must(frozen.frozen(), "again").current_len(), "length"),
        6
    );
}

#[test]
fn a_frozen_reader_reports_a_file_that_became_shorter() {
    let dir = TempDir::new("frozen-short");
    let path = dir.path().join("app.log");
    must(fs::write(&path, b"abcdef"), "write");
    let live = must(PositionedReader::open(&path, ReadLimits::default()), "open");
    let frozen = must(live.frozen(), "freeze");
    must(fs::write(&path, b"ab"), "shorten");
    assert_eq!(must(frozen.current_len(), "length"), 2);
}

#[test]
fn a_reader_can_end_before_the_file_does() {
    let dir = TempDir::new("ending-at");
    let path = dir.path().join("app.log");
    must(fs::write(&path, b"abcdef"), "write");
    let live = must(PositionedReader::open(&path, ReadLimits::default()), "open");
    let short = must(live.ending_at(4), "end");
    assert_eq!(must(short.current_len(), "length"), 4);
    let mut buf = [0; 8];
    let read = must(short.read_at(ByteOffset::new(2), &mut buf), "read");
    assert_eq!(&buf[..read], b"cd");

    // Never further than the file, or than the reader it is made from.
    assert_eq!(
        must(must(live.ending_at(100), "end").current_len(), "length"),
        6
    );
    assert_eq!(
        must(must(short.ending_at(100), "end").current_len(), "length"),
        4
    );
}
