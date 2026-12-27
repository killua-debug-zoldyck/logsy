//! Pathological inputs for the line index.

use std::fs::OpenOptions;
use std::io::Write;
use std::ops::ControlFlow;

use logsy_index::{BoundarySearch, BuildOutcome, IndexError, LineIndex, LineLookup, build_index};
use logsy_model::ByteOffset;

use crate::support::{CHUNK, TempDir, index_all, interval, must, reader, scanner, span, utf8};

const MIB: usize = 1024 * 1024;

#[test]
fn an_empty_file_builds_without_progress_reports() {
    let dir = TempDir::new("empty-build");
    let path = dir.file("empty.log", b"");
    let reader = reader(&path);
    let mut index = LineIndex::new(interval(4), utf8());
    let mut reports = 0;

    let outcome = must(
        build_index(&reader, &mut index, CHUNK, |_| {
            reports += 1;
            ControlFlow::Continue(())
        }),
        "build",
    );

    assert_eq!(outcome, BuildOutcome::Complete);
    assert_eq!(reports, 0);
    assert_eq!(index.line_count(), 0);
    assert!(!index.has_partial_line());
}

#[test]
fn a_giant_line_without_terminator_is_one_line_with_bounded_memory() {
    let dir = TempDir::new("giant");
    let path = dir.file("giant.log", &vec![b'x'; 20 * MIB]);
    let reader = reader(&path);
    let index = index_all(&reader, interval(1));
    let lookup = LineLookup::new(&index, &reader);
    let mut scanner = scanner();

    assert_eq!(index.line_count(), 1);
    assert!(index.has_partial_line());
    assert!(
        index.heap_bytes() <= 64,
        "heap bytes: {}",
        index.heap_bytes()
    );
    assert_eq!(
        must(lookup.line_span(&mut scanner, 1), "span"),
        Some(span(0, 20 * MIB as u64))
    );
    let middle = ByteOffset::new(10 * MIB as u64);
    assert_eq!(
        must(lookup.line_number_at(&mut scanner, middle), "number"),
        Some(1)
    );
    assert_eq!(
        must(
            scanner.line_start_containing(&reader, utf8(), middle, 64 * 1024),
            "back"
        ),
        BoundarySearch::BeyondScanLimit
    );
    assert_eq!(
        must(
            scanner.next_line_start(&reader, utf8(), middle, 64 * 1024),
            "forward"
        ),
        BoundarySearch::BeyondScanLimit
    );
}

#[test]
fn a_partial_record_is_counted_and_completes_when_the_writer_finishes_it() {
    let dir = TempDir::new("partial");
    let path = dir.file("app.log", b"first\nsecond, still being writ");
    let reader = reader(&path);
    let mut index = LineIndex::new(interval(1), utf8());
    must(
        build_index(&reader, &mut index, CHUNK, |_| ControlFlow::Continue(())),
        "build",
    );

    assert_eq!(
        index.line_count(),
        2,
        "the partial record is a line, not dropped"
    );
    assert!(index.has_partial_line());

    let mut writer = must(OpenOptions::new().append(true).open(&path), "open writer");
    must(writer.write_all(b"ten\r"), "append");
    must(
        build_index(&reader, &mut index, CHUNK, |_| ControlFlow::Continue(())),
        "rebuild",
    );
    assert!(index.has_partial_line(), "a CR still waits for its LF");
    let lookup = LineLookup::new(&index, &reader);
    let mut scanner = scanner();
    assert_eq!(
        must(lookup.line_span(&mut scanner, 2), "partial span"),
        Some(span(6, 34))
    );

    must(writer.write_all(b"\nthird\n"), "append");
    must(
        build_index(&reader, &mut index, CHUNK, |_| ControlFlow::Continue(())),
        "rebuild",
    );
    let lookup = LineLookup::new(&index, &reader);
    assert!(!index.has_partial_line());
    assert_eq!(index.line_count(), 3);
    assert_eq!(
        must(lookup.line_span(&mut scanner, 2), "completed span"),
        Some(span(6, 33))
    );
}

#[test]
fn a_source_that_shrinks_is_reported_not_misread() {
    let dir = TempDir::new("shrink");
    let path = dir.file("app.log", &b"0123456789\n".repeat(1000));
    let reader = reader(&path);
    let index = index_all(&reader, interval(16));

    must(
        OpenOptions::new().write(true).truncate(true).open(&path),
        "truncate",
    );

    let lookup = LineLookup::new(&index, &reader);
    let mut scanner = scanner();
    let result = lookup.line_start(&mut scanner, 900);
    assert!(
        matches!(result, Err(IndexError::SourceChanged { .. })),
        "got {result:?}"
    );
}

#[test]
fn a_source_that_shrinks_during_a_build_is_reported() {
    let dir = TempDir::new("shrink-build");
    let path = dir.file("app.log", &b"0123456789\n".repeat(1000));
    let reader = reader(&path);
    let mut index = LineIndex::new(interval(16), utf8());
    let mut truncated = false;

    let result = build_index(&reader, &mut index, 1024, |_| {
        if !truncated {
            must(
                OpenOptions::new().write(true).truncate(true).open(&path),
                "truncate",
            );
            truncated = true;
        }
        ControlFlow::Continue(())
    });

    assert!(
        matches!(result, Err(IndexError::SourceChanged { .. })),
        "got {result:?}"
    );
}

#[test]
fn binary_content_indexes_consistently() {
    let dir = TempDir::new("binary");
    let mut state = 99_u64;
    let bytes: Vec<u8> = (0..256 * 1024)
        .map(|_| {
            state = state
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            (state >> 56) as u8
        })
        .collect();
    let path = dir.file("binary.bin", &bytes);
    let reader = reader(&path);
    let index = index_all(&reader, interval(7));
    let lookup = LineLookup::new(&index, &reader);
    let mut scanner = scanner();

    let terminators = bytes.iter().filter(|byte| **byte == b'\n').count() as u64;
    let partial = u64::from(bytes.last() != Some(&b'\n'));
    assert_eq!(index.line_count(), terminators + partial);
    for line in (1..=index.line_count()).step_by(53) {
        let start = must(lookup.line_start(&mut scanner, line), "start").unwrap();
        assert_eq!(
            must(lookup.line_number_at(&mut scanner, start), "number"),
            Some(line)
        );
    }
}
