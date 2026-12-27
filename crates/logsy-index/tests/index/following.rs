//! Following a growing source: appended bytes delivered by
//! `logsy_io::AppendReader` extend a `LineIndex`, which counts a partial
//! final record as a line and completes it when the writer finishes it.

use std::fs::OpenOptions;
use std::io::Write;

use logsy_index::{LineIndex, LineLookup};
use logsy_io::{
    AppendReader, Appended, EncodingChoice, PositionedReader, ReadLimits, resolve_encoding,
};
use logsy_model::ByteOffset;

use crate::support::{TempDir, detected, interval, must, reader, scanner, span};

/// Feeds every delivery until nothing new is available.
fn follow(append: &mut AppendReader, reader: &PositionedReader, index: &mut LineIndex) {
    loop {
        match must(append.poll(reader), "poll") {
            Appended::Bytes { span, bytes, .. } => {
                assert_eq!(span.start().get(), index.indexed_bytes(), "contiguous");
                must(index.append(bytes), "index");
            }
            Appended::Nothing { .. } => return,
            Appended::Shrunk { .. } => panic!("the source did not shrink"),
        }
    }
}

#[test]
fn a_partial_record_is_a_partial_line_until_its_terminator_arrives() {
    let dir = TempDir::new("follow");
    let path = dir.file("app.log", b"");
    let reader = reader(&path);
    let encoding = resolve_encoding(EncodingChoice::Detect, b"");
    let mut writer = must(OpenOptions::new().append(true).open(&path), "writer");
    let mut append = AppendReader::new(encoding, ByteOffset::new(0), ReadLimits::default());
    let mut index = LineIndex::new(interval(2), encoding);

    must(writer.write_all(b"first\nsecond, still be"), "append");
    follow(&mut append, &reader, &mut index);
    assert_eq!(index.line_count(), 2);
    assert!(index.has_partial_line());

    must(writer.write_all(b"ing written\r"), "append");
    follow(&mut append, &reader, &mut index);
    assert!(index.has_partial_line(), "a CR still waits for its LF");

    must(writer.write_all(b"\nthird\n"), "append");
    follow(&mut append, &reader, &mut index);
    assert_eq!(index.line_count(), 3);
    assert!(!index.has_partial_line());
    let lookup = LineLookup::new(&index, &reader);
    let mut scanner = scanner();
    assert_eq!(
        must(lookup.line_span(&mut scanner, 2), "span"),
        Some(span(6, 33)),
        "the completed record is one line"
    );
}

#[test]
fn a_utf16_source_followed_in_single_bytes_indexes_like_a_whole_read() {
    let dir = TempDir::new("follow-utf16");
    let mut text = vec![0xFE, 0xFF];
    text.extend(
        "one\r\ntwo 😀\nthr"
            .encode_utf16()
            .flat_map(u16::to_be_bytes),
    );
    let path = dir.file("app.log", &text[..2]);
    let reader = reader(&path);
    let encoding = detected(&reader);
    let mut writer = must(OpenOptions::new().append(true).open(&path), "writer");
    let mut append = AppendReader::new(encoding, ByteOffset::new(0), ReadLimits::default());
    let mut index = LineIndex::new(interval(1), encoding);

    for byte in &text[2..] {
        must(writer.write_all(&[*byte]), "append");
        follow(&mut append, &reader, &mut index);
    }

    let whole = crate::support::index_all(&reader, interval(1));
    assert_eq!(index, whole);
    assert_eq!(index.line_count(), 3);
    assert!(index.has_partial_line());
}
