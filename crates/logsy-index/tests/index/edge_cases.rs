use logsy_index::LineLookup;
use logsy_model::ByteOffset;

use crate::support::{TempDir, index_all, interval, must, reader, scanner, span};

#[test]
fn an_empty_file_has_no_lines() {
    let dir = TempDir::new("empty");
    let path = dir.file("f.log", b"");
    let reader = reader(&path);
    let index = index_all(&reader, interval(4));
    let lookup = LineLookup::new(&index, &reader);
    let mut scanner = scanner();

    assert_eq!(index.line_count(), 0);
    assert_eq!(must(lookup.line_start(&mut scanner, 1), "start"), None);
    assert_eq!(
        must(
            lookup.line_number_at(&mut scanner, ByteOffset::new(0)),
            "number"
        ),
        None
    );
}

#[test]
fn line_zero_and_lines_past_the_end_do_not_exist() {
    let dir = TempDir::new("bounds");
    let path = dir.file("f.log", b"a\nb\n");
    let reader = reader(&path);
    let index = index_all(&reader, interval(4));
    let lookup = LineLookup::new(&index, &reader);
    let mut scanner = scanner();

    assert_eq!(index.line_count(), 2);
    assert_eq!(must(lookup.line_start(&mut scanner, 0), "line 0"), None);
    assert_eq!(must(lookup.line_start(&mut scanner, 3), "line 3"), None);
    assert_eq!(must(lookup.line_span(&mut scanner, 3), "span 3"), None);
}

#[test]
fn a_file_of_only_terminators_has_one_empty_line_per_terminator() {
    let dir = TempDir::new("only-lf");
    let path = dir.file("f.log", b"\n\r\n\n");
    let reader = reader(&path);
    let index = index_all(&reader, interval(1));
    let lookup = LineLookup::new(&index, &reader);
    let mut scanner = scanner();

    assert_eq!(index.line_count(), 3);
    assert_eq!(
        must(lookup.line_span(&mut scanner, 1), "1"),
        Some(span(0, 0))
    );
    assert_eq!(
        must(lookup.line_span(&mut scanner, 2), "2"),
        Some(span(1, 1))
    );
    assert_eq!(
        must(lookup.line_span(&mut scanner, 3), "3"),
        Some(span(3, 3))
    );
}

#[test]
fn a_lone_carriage_return_is_not_a_terminator() {
    let dir = TempDir::new("lone-cr");
    let path = dir.file("f.log", b"a\rb\nc\r");
    let reader = reader(&path);
    let index = index_all(&reader, interval(1));
    let lookup = LineLookup::new(&index, &reader);
    let mut scanner = scanner();

    assert_eq!(index.line_count(), 2);
    assert_eq!(
        must(lookup.line_span(&mut scanner, 1), "1"),
        Some(span(0, 3))
    );
    assert_eq!(
        must(lookup.line_span(&mut scanner, 2), "2"),
        Some(span(4, 6)),
        "a final CR stays content"
    );
}

#[test]
fn offsets_past_the_indexed_bytes_have_no_line_number_yet() {
    let dir = TempDir::new("past-end");
    let path = dir.file("f.log", b"a\nb\n");
    let reader = reader(&path);
    let index = index_all(&reader, interval(1));
    let lookup = LineLookup::new(&index, &reader);
    let mut scanner = scanner();

    assert_eq!(
        must(
            lookup.line_number_at(&mut scanner, ByteOffset::new(4)),
            "end"
        ),
        None
    );
    assert_eq!(
        must(
            lookup.line_number_at(&mut scanner, ByteOffset::new(u64::MAX)),
            "max"
        ),
        None
    );
}
