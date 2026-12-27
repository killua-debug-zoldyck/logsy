//! Reading every physical line of a source in order with bounded memory
//! (`LineStream`, used by search).

use std::fs::OpenOptions;

use log_gen::{Encoding, LineEnding};
use logsy_index::{IndexError, LineStream, NextLine};
use logsy_io::PositionedReader;
use logsy_model::{ByteSpan, CancellationToken};

use crate::support::{TempDir, detected, must, reader, reference_lines, span, utf8};

/// Every line the stream yields: number, span, bytes and whether truncated.
fn collect(
    reader: &PositionedReader,
    chunk_len: usize,
    max_line_len: usize,
) -> Vec<(u64, ByteSpan, Vec<u8>, bool)> {
    let mut stream = must(
        LineStream::new(reader, detected(reader), chunk_len, max_line_len),
        "stream",
    );
    let token = CancellationToken::new();
    let mut lines = Vec::new();
    while let NextLine::Line(line) = must(stream.next_line(&token), "next line") {
        lines.push((line.number, line.span, line.bytes.to_vec(), line.truncated));
    }
    lines
}

fn assert_matches_reference(bytes: &[u8], expected: &[ByteSpan], reader: &PositionedReader) {
    for chunk_len in [1, 3, 7, 4096] {
        let lines = collect(reader, chunk_len, 64 * 1024);
        assert_eq!(lines.len(), expected.len(), "chunk length {chunk_len}");
        for (zero_based, ((number, found, line_bytes, truncated), want)) in
            lines.iter().zip(expected).enumerate()
        {
            assert_eq!(*number, zero_based as u64 + 1);
            assert_eq!(found, want, "line {number}, chunk length {chunk_len}");
            let range = want.start().get() as usize..want.end().get() as usize;
            assert_eq!(
                line_bytes.as_slice(),
                &bytes[range],
                "bytes of line {number}"
            );
            assert!(!truncated);
        }
    }
}

#[test]
fn utf8_lines_stream_in_order_for_any_chunk_length() {
    for (line_ending, partial) in [
        (LineEnding::Lf, false),
        (LineEnding::CrLf, true),
        (LineEnding::Mixed, true),
    ] {
        let dir = TempDir::new("stream-utf8");
        let (path, bytes, physical_lines) = dir.generated(line_ending, 48 * 1024, partial);
        let reader = reader(&path);
        let expected = reference_lines(&bytes);
        assert_eq!(expected.len() as u64, physical_lines);
        assert_matches_reference(&bytes, &expected, &reader);
    }
}

#[test]
fn utf16_lines_stream_in_code_units() {
    for encoding in [Encoding::Utf16Le, Encoding::Utf16Be] {
        let dir = TempDir::new("stream-utf16");
        let (path, bytes, physical_lines) =
            dir.generated_in(encoding, LineEnding::Mixed, 48 * 1024, true);
        let reader = reader(&path);
        let lines = collect(&reader, 3, 64 * 1024);
        assert_eq!(lines.len() as u64, physical_lines, "{encoding:?}");
        for (_, found, line_bytes, _) in &lines {
            assert_eq!(found.start().get() % 2, 0, "lines start on code units");
            let range = found.start().get() as usize..found.end().get() as usize;
            assert_eq!(line_bytes.as_slice(), &bytes[range]);
        }
        assert_eq!(
            lines[0].1.start().get(),
            2,
            "the first line follows the BOM"
        );
    }
}

#[test]
fn an_overlong_line_is_yielded_once_truncated_with_its_full_span() {
    let dir = TempDir::new("stream-long");
    let mut contents = b"short\r\n".to_vec();
    contents.extend(std::iter::repeat_n(b'x', 100));
    contents.extend(b"\r\nafter\nend");
    let path = dir.file("f.log", &contents);
    let reader = reader(&path);

    for chunk_len in [1, 4, 16] {
        let lines = collect(&reader, chunk_len, 10);
        assert_eq!(
            lines,
            vec![
                (1, span(0, 5), b"short".to_vec(), false),
                (2, span(7, 107), vec![b'x'; 10], true),
                (3, span(109, 114), b"after".to_vec(), false),
                (4, span(115, 118), b"end".to_vec(), false),
            ],
            "chunk length {chunk_len}"
        );
    }
}

#[test]
fn a_carriage_return_before_a_line_feed_after_a_truncated_prefix_is_dropped() {
    let dir = TempDir::new("stream-long-cr");
    // The CR is the last byte of the 10-byte prefix; the LF follows it.
    let path = dir.file("f.log", b"123456789\r\nnext");
    let reader = reader(&path);

    let lines = collect(&reader, 3, 10);
    assert_eq!(lines[0].1, span(0, 9));
    assert_eq!(lines[0].2, b"123456789".to_vec());
    assert!(!lines[0].3, "the whole content fitted");
    assert_eq!(lines[1].1, span(11, 15));
}

#[test]
fn an_overlong_final_line_without_terminator_runs_to_the_end() {
    let dir = TempDir::new("stream-long-end");
    let path = dir.file("f.log", &[b'y'; 50]);
    let reader = reader(&path);

    let lines = collect(&reader, 7, 8);
    assert_eq!(lines, vec![(1, span(0, 50), vec![b'y'; 8], true)]);
}

#[test]
fn empty_sources_and_lone_byte_order_marks_have_no_lines() {
    let dir = TempDir::new("stream-empty");
    for contents in [&b""[..], b"\xFF\xFE", b"\xEF\xBB\xBF"] {
        let path = dir.file("f.log", contents);
        assert!(collect(&reader(&path), 4, 16).is_empty(), "{contents:?}");
    }
    let path = dir.file("g.log", b"\n");
    assert_eq!(
        collect(&reader(&path), 4, 16),
        vec![(1, span(0, 0), Vec::new(), false)]
    );
}

#[test]
fn a_source_that_shrinks_while_streaming_is_reported() {
    let dir = TempDir::new("stream-shrink");
    let path = dir.file("f.log", &b"0123456789\n".repeat(100));
    let reader = reader(&path);
    let mut stream = must(LineStream::new(&reader, utf8(), 16, 64), "stream");
    let token = CancellationToken::new();
    must(stream.next_line(&token), "first line");

    must(
        OpenOptions::new().write(true).truncate(true).open(&path),
        "truncate",
    );

    let mut result = Ok(None);
    for _ in 0..100 {
        result = stream.next_line(&token).map(|next| match next {
            NextLine::Line(line) => Some(line.number),
            NextLine::End | NextLine::Cancelled => None,
        });
        if result.is_err() {
            break;
        }
    }
    assert!(
        matches!(result, Err(IndexError::SourceChanged { .. })),
        "got {result:?}"
    );
}

#[test]
fn zero_lengths_are_rejected() {
    let dir = TempDir::new("stream-zero");
    let path = dir.file("f.log", b"a\n");
    let reader = reader(&path);

    assert!(matches!(
        LineStream::new(&reader, utf8(), 0, 16),
        Err(IndexError::InvalidChunkLen { .. })
    ));
    assert!(matches!(
        LineStream::new(&reader, utf8(), 16, 0),
        Err(IndexError::InvalidMaxLineLen { .. })
    ));
}

#[test]
fn a_cancelled_token_stops_before_the_next_read_and_the_stream_can_resume() {
    let dir = TempDir::new("stream-cancel");
    let path = dir.file("f.log", b"one\ntwo\nthree\n");
    let reader = reader(&path);
    let mut stream = must(LineStream::new(&reader, utf8(), 4, 64), "stream");
    let running = CancellationToken::new();
    let cancelled = CancellationToken::new();
    cancelled.cancel();

    assert!(matches!(
        must(stream.next_line(&cancelled), "cancelled"),
        NextLine::Cancelled
    ));
    let NextLine::Line(first) = must(stream.next_line(&running), "resume") else {
        panic!("no first line after resuming");
    };
    assert_eq!((first.number, first.span), (1, span(0, 3)));
}

#[test]
fn a_stream_can_start_at_any_line_start() {
    let dir = TempDir::new("stream-start");
    let path = dir.file("f.log", b"one\r\ntwo\nthree");
    let reader = reader(&path);
    let token = CancellationToken::new();
    let mut stream = must(
        LineStream::starting_at(&reader, utf8(), 2, 64, logsy_model::ByteOffset::new(5), 2),
        "stream",
    );

    let mut lines = Vec::new();
    while let NextLine::Line(line) = must(stream.next_line(&token), "next") {
        lines.push((line.number, line.span, line.bytes.to_vec()));
    }

    assert_eq!(
        lines,
        vec![
            (2, span(5, 8), b"two".to_vec()),
            (3, span(9, 14), b"three".to_vec())
        ]
    );
}
