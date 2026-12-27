//! Opening the same file again, with a handle of its own, for reading in
//! parallel: only the very same file, with the reader's limits and end.

use std::fs;
use std::io::Write;

use logsy_io::{PositionedReader, ReadLimits};
use logsy_model::ByteOffset;

use crate::support::{TempDir, must};

fn read_all(reader: &PositionedReader) -> Vec<u8> {
    let mut buf = vec![0; reader.limits().max_read_len().min(64)];
    let read = must(reader.read_at(ByteOffset::new(0), &mut buf), "read");
    buf.truncate(read);
    buf
}

#[test]
fn a_reopened_reader_reads_the_same_file_with_the_same_limits() {
    let dir = TempDir::new("reopen");
    let path = dir.file("app.log", b"one\ntwo\n");
    let limits = must(ReadLimits::new(16), "limits");
    let reader = must(PositionedReader::open(&path, limits), "open");
    let again = must(reader.reopen(), "reopen").unwrap_or_else(|| panic!("not reopened"));

    assert_eq!(read_all(&again), b"one\ntwo\n");
    assert_eq!(again.limits(), limits);
    assert_eq!(again.path(), reader.path());
}

#[test]
fn a_reopened_frozen_reader_keeps_its_end() {
    let dir = TempDir::new("reopen-frozen");
    let path = dir.file("app.log", b"abcdef");
    let reader = must(PositionedReader::open(&path, ReadLimits::default()), "open");
    let frozen = must(reader.ending_at(4), "freeze");
    let mut file = must(fs::OpenOptions::new().append(true).open(&path), "append");
    must(file.write_all(b"ghi"), "append");

    let again = must(frozen.reopen(), "reopen").unwrap_or_else(|| panic!("not reopened"));
    assert_eq!(must(again.current_len(), "length"), 4);
    assert_eq!(read_all(&again), b"abcd");
}

#[test]
fn another_file_at_the_path_is_not_reopened() {
    let dir = TempDir::new("reopen-replaced");
    let path = dir.file("app.log", b"first");
    let reader = must(PositionedReader::open(&path, ReadLimits::default()), "open");
    let moved = dir.path().join("app.log.1");
    must(fs::rename(&path, &moved), "rotate");
    must(fs::write(&path, b"second"), "new file");

    assert!(must(reader.reopen(), "reopen").is_none());
    assert_eq!(read_all(&reader), b"first", "the reader keeps its own file");
}

#[test]
fn a_path_with_no_file_is_not_reopened() {
    let dir = TempDir::new("reopen-gone");
    let path = dir.file("app.log", b"gone soon");
    let reader = must(PositionedReader::open(&path, ReadLimits::default()), "open");
    let moved = dir.path().join("elsewhere.log");
    must(fs::rename(&path, &moved), "move");

    assert!(must(reader.reopen(), "reopen").is_none());
}
