//! Scrolling by byte offset works before the index reaches the offset.

use std::ops::ControlFlow;

use logsy_index::{BoundarySearch, LineIndex, LineLookup, build_index};
use logsy_model::ByteOffset;

use crate::support::{TempDir, interval, must, reader, reference_lines, scanner, utf8};

#[test]
fn line_starts_are_found_beyond_the_indexed_region() {
    let dir = TempDir::new("scroll");
    let (path, bytes, _) = dir.generated(log_gen::LineEnding::Mixed, 300 * 1024, true);
    let reader = reader(&path);
    let mut index = LineIndex::new(interval(16), utf8());
    must(
        build_index(&reader, &mut index, 4096, |_| ControlFlow::Break(())),
        "partial build",
    );
    assert!(
        index.indexed_bytes() < bytes.len() as u64 / 2,
        "index is far from complete"
    );
    let lines = reference_lines(&bytes);
    let mut scanner = scanner();
    let lookup = LineLookup::new(&index, &reader);

    for (zero_based, line) in lines.iter().enumerate().skip(lines.len() / 2).step_by(97) {
        let middle = ByteOffset::new((line.start().get() + line.end().get()) / 2);
        let found = must(
            scanner.line_start_containing(&reader, utf8(), middle, 1 << 20),
            "start",
        );
        assert_eq!(
            found,
            BoundarySearch::Found(line.start()),
            "line containing {}",
            middle.get()
        );

        let next = must(
            scanner.next_line_start(&reader, utf8(), middle, 1 << 20),
            "next",
        );
        match lines.get(zero_based + 1) {
            Some(following) => assert_eq!(next, BoundarySearch::Found(following.start())),
            None => assert_eq!(next, BoundarySearch::EndOfSource),
        }

        let pending = must(lookup.line_number_at(&mut scanner, middle), "line number");
        assert_eq!(pending, None, "line numbers beyond the index are pending");
    }
}

#[test]
fn the_first_line_starts_at_zero() {
    let dir = TempDir::new("first");
    let path = dir.file("f.log", b"first line\nsecond\n");
    let reader = reader(&path);
    let mut scanner = scanner();

    let found = must(
        scanner.line_start_containing(&reader, utf8(), ByteOffset::new(5), 100),
        "start",
    );
    assert_eq!(found, BoundarySearch::Found(ByteOffset::new(0)));
}

#[test]
fn an_offset_on_a_terminator_belongs_to_the_line_it_ends() {
    let dir = TempDir::new("on-lf");
    let path = dir.file("f.log", b"ab\r\ncd\n");
    let reader = reader(&path);
    let mut scanner = scanner();

    for offset in [2, 3] {
        let found = must(
            scanner.line_start_containing(&reader, utf8(), ByteOffset::new(offset), 100),
            "start",
        );
        assert_eq!(
            found,
            BoundarySearch::Found(ByteOffset::new(0)),
            "offset {offset}"
        );
        let next = must(
            scanner.next_line_start(&reader, utf8(), ByteOffset::new(offset), 100),
            "next",
        );
        assert_eq!(
            next,
            BoundarySearch::Found(ByteOffset::new(4)),
            "offset {offset}"
        );
    }
}

#[test]
fn scans_stop_at_their_limit_on_a_long_line() {
    let dir = TempDir::new("limit");
    let mut contents = b"short\n".to_vec();
    contents.extend(std::iter::repeat_n(b'x', 50_000));
    contents.extend(b"\nafter\n");
    let path = dir.file("f.log", &contents);
    let reader = reader(&path);
    let mut scanner = scanner();
    let middle = ByteOffset::new(25_000);

    let back = must(
        scanner.line_start_containing(&reader, utf8(), middle, 1_000),
        "back",
    );
    let forward = must(
        scanner.next_line_start(&reader, utf8(), middle, 1_000),
        "forward",
    );

    assert_eq!(back, BoundarySearch::BeyondScanLimit);
    assert_eq!(forward, BoundarySearch::BeyondScanLimit);
    let back = must(
        scanner.line_start_containing(&reader, utf8(), middle, 100_000),
        "back, larger limit",
    );
    assert_eq!(back, BoundarySearch::Found(ByteOffset::new(6)));
}

#[test]
fn next_line_start_after_the_last_terminator_is_the_end() {
    let dir = TempDir::new("end");
    let path = dir.file("f.log", b"a\nb\n");
    let reader = reader(&path);
    let mut scanner = scanner();

    let next = must(
        scanner.next_line_start(&reader, utf8(), ByteOffset::new(2), 100),
        "next",
    );
    assert_eq!(
        next,
        BoundarySearch::Found(ByteOffset::new(4)),
        "line 2 ends with LF"
    );
    let after = must(
        scanner.next_line_start(&reader, utf8(), ByteOffset::new(4), 100),
        "after",
    );
    assert_eq!(after, BoundarySearch::EndOfSource);
}
