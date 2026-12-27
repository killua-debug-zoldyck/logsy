use log_gen::LineEnding;
use logsy_index::LineLookup;
use logsy_model::ByteOffset;

use crate::support::{TempDir, index_all, interval, must, reader, reference_lines, scanner};

/// Every line's start, span and the line number of each byte position that
/// starts or ends a line match the reference split.
fn assert_mapping(line_ending: LineEnding, partial: bool, every: u64) {
    let dir = TempDir::new("mapping");
    let (path, bytes, physical_lines) = dir.generated(line_ending, 200 * 1024, partial);
    let reader = reader(&path);
    let index = index_all(&reader, interval(every));
    let expected = reference_lines(&bytes);
    let lookup = LineLookup::new(&index, &reader);
    let mut scanner = scanner();

    assert_eq!(
        index.line_count(),
        physical_lines,
        "line count matches log-gen"
    );
    assert_eq!(index.line_count(), expected.len() as u64);
    for (zero_based, expected_span) in expected.iter().enumerate() {
        let line = zero_based as u64 + 1;
        let start = must(lookup.line_start(&mut scanner, line), "line_start");
        assert_eq!(start, Some(expected_span.start()), "start of line {line}");
        let span = must(lookup.line_span(&mut scanner, line), "line_span");
        assert_eq!(span, Some(*expected_span), "span of line {line}");
        let number = must(
            lookup.line_number_at(&mut scanner, expected_span.start()),
            "number",
        );
        assert_eq!(number, Some(line), "line number at start of line {line}");
        if !expected_span.is_empty() {
            let last = ByteOffset::new(expected_span.end().get() - 1);
            let number = must(lookup.line_number_at(&mut scanner, last), "number");
            assert_eq!(
                number,
                Some(line),
                "line number at last byte of line {line}"
            );
        }
    }
}

#[test]
fn lf_lines_map_to_their_bytes() {
    assert_mapping(LineEnding::Lf, false, 16);
}

#[test]
fn crlf_lines_map_to_their_bytes_without_the_carriage_return() {
    assert_mapping(LineEnding::CrLf, false, 16);
}

#[test]
fn mixed_line_endings_map_to_their_bytes() {
    assert_mapping(LineEnding::Mixed, false, 16);
}

#[test]
fn a_final_line_without_terminator_is_a_line() {
    assert_mapping(LineEnding::CrLf, true, 16);
}

#[test]
fn mapping_holds_for_an_interval_of_one_and_the_default() {
    assert_mapping(LineEnding::Mixed, true, 1);
    assert_mapping(
        LineEnding::Mixed,
        true,
        logsy_index::DEFAULT_CHECKPOINT_INTERVAL,
    );
}

#[test]
fn the_terminator_bytes_belong_to_their_line() {
    let dir = TempDir::new("terminator");
    let path = dir.file("f.log", b"ab\r\ncd\n");
    let reader = reader(&path);
    let index = index_all(&reader, interval(2));
    let lookup = LineLookup::new(&index, &reader);
    let mut scanner = scanner();

    for (offset, line) in [(0, 1), (2, 1), (3, 1), (4, 2), (6, 2)] {
        let number = must(
            lookup.line_number_at(&mut scanner, ByteOffset::new(offset)),
            "number",
        );
        assert_eq!(number, Some(line), "offset {offset}");
    }
}
