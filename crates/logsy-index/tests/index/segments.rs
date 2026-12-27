//! Streaming the lines of one segment of a source (`LineStream::segment`,
//! used by parallel search): the segments of a source, read in turn, give
//! exactly the lines of the whole source, wherever their boundaries fall.

use log_gen::{Encoding, LineEnding};
use logsy_index::{LineStream, NextLine};
use logsy_io::PositionedReader;
use logsy_model::{ByteSpan, CancellationToken};

use crate::support::{TempDir, detected, must, reader, span};

type Line = (u64, ByteSpan, Vec<u8>, bool);

fn drain(mut stream: LineStream<'_>) -> Vec<Line> {
    let token = CancellationToken::new();
    let mut lines = Vec::new();
    while let NextLine::Line(line) = must(stream.next_line(&token), "next line") {
        lines.push((line.number, line.span, line.bytes.to_vec(), line.truncated));
    }
    lines
}

fn whole(reader: &PositionedReader, chunk_len: usize, max_line_len: usize) -> Vec<Line> {
    drain(must(
        LineStream::new(reader, detected(reader), chunk_len, max_line_len),
        "stream",
    ))
}

/// The lines of every segment of `segment_len` bytes, in turn, numbered on
/// from the lines of the earlier segments.
fn by_segments(
    reader: &PositionedReader,
    chunk_len: usize,
    max_line_len: usize,
    segment_len: u64,
) -> Vec<Line> {
    let len = must(reader.current_len(), "length");
    let encoding = detected(reader);
    let mut lines = Vec::new();
    let mut start = 0;
    while start < len {
        let end = (start + segment_len).min(len);
        let segment = span(start, end);
        let before = lines.len() as u64;
        let stream = must(
            LineStream::segment(reader, encoding, chunk_len, max_line_len, segment, len),
            "segment",
        );
        for (number, line, bytes, truncated) in drain(stream) {
            assert!(
                line.start() >= segment.start() && line.start() < segment.end(),
                "a line of segment {segment:?} starts at {line:?}"
            );
            lines.push((before + number, line, bytes, truncated));
        }
        start = end;
    }
    lines
}

fn assert_segments_give_the_whole(name: &str, reader: &PositionedReader, max_line_len: usize) {
    let len = must(reader.current_len(), "length");
    for chunk_len in [1, 3, 4096] {
        let expected = whole(reader, chunk_len, max_line_len);
        assert!(!expected.is_empty(), "{name}: no lines");
        for segment_len in [1, 2, 3, 5, 64, 301, len, len + 10] {
            assert_eq!(
                by_segments(reader, chunk_len, max_line_len, segment_len),
                expected,
                "{name}: chunk {chunk_len}, segment {segment_len}, max line {max_line_len}"
            );
        }
    }
}

/// Boundaries everywhere: inside CRLF pairs, multibyte characters, a line
/// longer than the maximum, an empty line and a final line without
/// terminator.
fn crafted() -> Vec<u8> {
    let mut bytes = Vec::new();
    bytes.extend_from_slice("Zürich\r\n東京\n\r\n\nlone\rcr\n".as_bytes());
    bytes.extend_from_slice(&[b'x'; 40]);
    bytes.extend_from_slice("\r\nend 😀".as_bytes());
    bytes
}

fn utf16(text: &[u8], little_endian: bool) -> Vec<u8> {
    let text = String::from_utf8_lossy(text);
    let mut bytes: Vec<u8> = if little_endian {
        vec![0xFF, 0xFE]
    } else {
        vec![0xFE, 0xFF]
    };
    for unit in text.encode_utf16() {
        bytes.extend(if little_endian {
            unit.to_le_bytes()
        } else {
            unit.to_be_bytes()
        });
    }
    bytes
}

#[test]
fn segments_of_crafted_text_give_every_line_once() {
    let dir = TempDir::new("segments-crafted");
    let mut with_bom = vec![0xEF, 0xBB, 0xBF];
    with_bom.extend_from_slice(&crafted());
    let files = [
        ("utf8", crafted()),
        ("utf8 bom", with_bom),
        ("utf16 le", utf16(&crafted(), true)),
        ("utf16 be", utf16(&crafted(), false)),
    ];
    for (name, bytes) in files {
        let path = dir.file(&format!("{}.log", name.replace(' ', "-")), &bytes);
        let reader = reader(&path);
        assert_segments_give_the_whole(name, &reader, 64 * 1024);
        assert_segments_give_the_whole(name, &reader, 16);
    }
}

#[test]
fn segments_of_generated_logs_give_every_line_once() {
    for (encoding, line_ending) in [
        (Encoding::Utf8, LineEnding::Mixed),
        (Encoding::Utf8Bom, LineEnding::CrLf),
        (Encoding::Utf16Le, LineEnding::Mixed),
        (Encoding::Utf16Be, LineEnding::Lf),
    ] {
        let dir = TempDir::new("segments-generated");
        let (path, _, _) = dir.generated_in(encoding, line_ending, 12 * 1024, true);
        let reader = reader(&path);
        assert_segments_give_the_whole(&format!("{encoding:?}"), &reader, 4096);
    }
}

#[test]
fn a_segment_inside_a_line_longer_than_itself_has_no_lines() {
    let dir = TempDir::new("segments-inside");
    let path = dir.file("f.log", &[b"a\n".as_slice(), &[b'x'; 100], b"\nb"].concat());
    let reader = reader(&path);
    let stream = must(
        LineStream::segment(&reader, detected(&reader), 7, 64, span(10, 50), 104),
        "segment",
    );
    assert_eq!(drain(stream), Vec::<Line>::new());
}

#[test]
fn a_segment_ends_at_the_given_source_length_even_if_the_source_is_longer() {
    let dir = TempDir::new("segments-length");
    let path = dir.file("f.log", b"one\ntwo\nthree");
    let reader = reader(&path);
    let stream = must(
        LineStream::segment(&reader, detected(&reader), 4, 64, span(2, 10), 10),
        "segment",
    );
    assert_eq!(
        drain(stream),
        vec![
            (1, span(4, 7), b"two".to_vec(), false),
            (2, span(8, 10), b"th".to_vec(), false)
        ]
    );
}

#[test]
fn a_cancelled_token_stops_the_search_for_the_first_line_and_it_can_resume() {
    let dir = TempDir::new("segments-cancel");
    let path = dir.file("f.log", b"one\ntwo\nthree\n");
    let reader = reader(&path);
    let mut stream = must(
        LineStream::segment(&reader, detected(&reader), 2, 64, span(1, 14), 14),
        "segment",
    );
    let cancelled = CancellationToken::new();
    cancelled.cancel();

    assert!(matches!(
        must(stream.next_line(&cancelled), "cancelled"),
        NextLine::Cancelled
    ));
    let NextLine::Line(first) = must(stream.next_line(&CancellationToken::new()), "resume") else {
        panic!("no line after resuming");
    };
    assert_eq!((first.number, first.span), (1, span(4, 7)));
}

#[test]
fn a_segment_past_the_end_has_no_lines() {
    let dir = TempDir::new("segments-past");
    let path = dir.file("f.log", b"one\n");
    let reader = reader(&path);
    let stream = must(
        LineStream::segment(
            &reader,
            detected(&reader),
            4,
            64,
            span(4, 8),
            must(reader.current_len(), "length"),
        ),
        "segment",
    );
    assert_eq!(drain(stream), Vec::<Line>::new());
}
