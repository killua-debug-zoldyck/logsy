//! UTF-16 sources are line-indexed in code units, not bytes.

use std::ops::ControlFlow;

use log_gen::{Encoding, LineEnding};
use logsy_index::{BoundarySearch, LineIndex, LineLookup, LineScanner, build_index};
use logsy_io::{EncodingChoice, ResolvedEncoding, SourceEncoding, decode, resolve_encoding};
use logsy_model::{ByteOffset, ByteSpan};

use crate::support::{
    CHUNK, TempDir, detected, index_all, interval, must, reader, scanner, span, utf8,
};

const UTF16_LE_BOM: &[u8] = b"\xFF\xFE";

fn utf16_le_bytes(text: &str) -> Vec<u8> {
    let mut bytes = UTF16_LE_BOM.to_vec();
    bytes.extend(text.encode_utf16().flat_map(u16::to_le_bytes));
    bytes
}

fn utf16_be_bytes(text: &str) -> Vec<u8> {
    let mut bytes = b"\xFE\xFF".to_vec();
    bytes.extend(text.encode_utf16().flat_map(u16::to_be_bytes));
    bytes
}

fn unit_reader(encoding: SourceEncoding) -> fn([u8; 2]) -> u16 {
    match encoding {
        SourceEncoding::Utf16Be => u16::from_be_bytes,
        SourceEncoding::Utf16Le | SourceEncoding::Utf8 => u16::from_le_bytes,
    }
}

/// Reference: the content span of every physical line, by an independent
/// split of the code units after the byte order mark on LF, with a CR unit
/// before the LF dropped.
fn reference_utf16_lines(bytes: &[u8], resolved: ResolvedEncoding) -> Vec<ByteSpan> {
    let content_start = resolved.content_start.get() as usize;
    let unit = unit_reader(resolved.encoding);
    let units: Vec<u16> = bytes[content_start..]
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| unit(*pair))
        .collect();
    let offset = |unit_index: usize| (content_start + 2 * unit_index) as u64;
    let mut lines = Vec::new();
    let mut start = 0_usize;
    for (position, code_unit) in units.iter().enumerate() {
        if *code_unit == 0x000A {
            let end = if position > start && units[position - 1] == 0x000D {
                position - 1
            } else {
                position
            };
            lines.push(span(offset(start), offset(end)));
            start = position + 1;
        }
    }
    if offset(start) < bytes.len() as u64 {
        lines.push(span(offset(start), bytes.len() as u64));
    }
    lines
}

/// Reference: the text of every physical line, by splitting the decoded
/// content on LF and dropping a CR before it.
fn reference_texts(bytes: &[u8], resolved: ResolvedEncoding) -> Vec<String> {
    let start = resolved.content_start;
    let whole = decode(resolved.encoding, &bytes[start.get() as usize..], start);
    let mut texts: Vec<String> = whole
        .text()
        .split('\n')
        .map(|line| line.strip_suffix('\r').unwrap_or(line).to_owned())
        .collect();
    if whole.text().ends_with('\n') || whole.text().is_empty() {
        texts.pop();
    }
    texts
}

fn decoded(bytes: &[u8], encoding: SourceEncoding, line: ByteSpan) -> String {
    let range = line.start().get() as usize..line.end().get() as usize;
    decode(encoding, &bytes[range], line.start())
        .text()
        .to_owned()
}

fn assert_utf16_mapping(encoding: Encoding, line_ending: LineEnding, partial: bool, every: u64) {
    let dir = TempDir::new("utf16-mapping");
    let (path, bytes, physical_lines) =
        dir.generated_in(encoding, line_ending, 200 * 1024, partial);
    let reader = reader(&path);
    let resolved = detected(&reader);
    let index = index_all(&reader, interval(every));
    let expected = reference_utf16_lines(&bytes, resolved);
    let texts = reference_texts(&bytes, resolved);
    let lookup = LineLookup::new(&index, &reader);
    let mut scanner = scanner();

    assert_eq!(
        index.line_count(),
        physical_lines,
        "line count matches log-gen"
    );
    assert_eq!(expected.len() as u64, physical_lines, "reference split");
    assert_eq!(texts.len() as u64, physical_lines, "reference text split");
    assert_eq!(index.has_partial_line(), partial);
    for (zero_based, expected_span) in expected.iter().enumerate() {
        let line = zero_based as u64 + 1;
        let start = must(lookup.line_start(&mut scanner, line), "line_start");
        assert_eq!(start, Some(expected_span.start()), "start of line {line}");
        let found = must(lookup.line_span(&mut scanner, line), "line_span");
        assert_eq!(found, Some(*expected_span), "span of line {line}");
        assert_eq!(
            decoded(&bytes, resolved.encoding, *expected_span),
            texts[zero_based],
            "text of line {line}"
        );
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
fn utf16_le_lf_lines_map_to_their_bytes() {
    assert_utf16_mapping(Encoding::Utf16Le, LineEnding::Lf, false, 16);
}

#[test]
fn utf16_le_crlf_lines_map_to_their_bytes_without_the_carriage_return() {
    assert_utf16_mapping(Encoding::Utf16Le, LineEnding::CrLf, false, 16);
}

#[test]
fn utf16_le_mixed_lines_map_to_their_bytes() {
    assert_utf16_mapping(Encoding::Utf16Le, LineEnding::Mixed, false, 16);
}

#[test]
fn utf16_be_lf_lines_map_to_their_bytes() {
    assert_utf16_mapping(Encoding::Utf16Be, LineEnding::Lf, false, 16);
}

#[test]
fn utf16_be_crlf_lines_map_to_their_bytes_without_the_carriage_return() {
    assert_utf16_mapping(Encoding::Utf16Be, LineEnding::CrLf, false, 16);
}

#[test]
fn utf16_be_mixed_lines_map_to_their_bytes() {
    assert_utf16_mapping(Encoding::Utf16Be, LineEnding::Mixed, false, 16);
}

#[test]
fn a_partial_final_utf16_record_is_a_line() {
    assert_utf16_mapping(Encoding::Utf16Le, LineEnding::CrLf, true, 16);
    assert_utf16_mapping(Encoding::Utf16Be, LineEnding::Mixed, true, 1);
    assert_utf16_mapping(
        Encoding::Utf16Le,
        LineEnding::Mixed,
        true,
        logsy_index::DEFAULT_CHECKPOINT_INTERVAL,
    );
}

/// Appends `bytes` in chunks of `chunk_len`.
fn index_in_chunks(bytes: &[u8], chunk_len: usize, resolved: ResolvedEncoding) -> LineIndex {
    let mut index = LineIndex::new(interval(3), resolved);
    for chunk in bytes.chunks(chunk_len) {
        must(index.append(chunk), "append");
    }
    index
}

#[test]
fn a_code_unit_split_across_chunks_does_not_change_the_index() {
    for encoding in [Encoding::Utf16Le, Encoding::Utf16Be] {
        let dir = TempDir::new("utf16-chunks");
        let (path, bytes, physical_lines) =
            dir.generated_in(encoding, LineEnding::Mixed, 64 * 1024, true);
        let resolved = detected(&reader(&path));
        let whole = index_in_chunks(&bytes, bytes.len(), resolved);
        assert_eq!(whole.line_count(), physical_lines);

        for chunk_len in [1, 2, 3, 5, 7, 4095] {
            assert_eq!(
                index_in_chunks(&bytes, chunk_len, resolved),
                whole,
                "{encoding:?}, chunk length {chunk_len}"
            );
        }
    }
}

#[test]
fn odd_build_chunks_and_scan_buffers_give_the_same_lines() {
    let dir = TempDir::new("utf16-odd");
    let (path, bytes, _) = dir.generated_in(Encoding::Utf16Be, LineEnding::CrLf, 32 * 1024, true);
    let reader = reader(&path);
    let resolved = detected(&reader);
    let mut index = LineIndex::new(interval(5), resolved);
    must(
        build_index(&reader, &mut index, 3, |_| ControlFlow::Continue(())),
        "build",
    );
    assert_eq!(index, index_all(&reader, interval(5)));

    let expected = reference_utf16_lines(&bytes, resolved);
    let lookup = LineLookup::new(&index, &reader);
    for chunk_len in [1, 3, 7] {
        let mut scanner = must(LineScanner::new(chunk_len), "scanner");
        for (zero_based, expected_span) in expected.iter().enumerate().step_by(7) {
            let line = zero_based as u64 + 1;
            let found = must(lookup.line_span(&mut scanner, line), "span");
            assert_eq!(
                found,
                Some(*expected_span),
                "scan buffer {chunk_len}, line {line}"
            );
        }
    }
}

#[test]
fn code_units_containing_terminator_bytes_are_not_terminators() {
    let dir = TempDir::new("utf16-lookalike");
    // U+0A41 and U+0D0A contain the bytes 0x0A and 0x0D; U+0A00 followed by
    // U+0100 puts `0A 00` (an LE line feed) at an odd offset in LE, and
    // U+4100 followed by U+0A41 puts `00 0A` at an odd offset in BE.
    let text = "\u{0A41}\u{0D0A}\u{0A00}\u{0100}\u{4100}\u{0A41}\r\nsecond";
    for (bytes, encoding) in [
        (utf16_le_bytes(text), SourceEncoding::Utf16Le),
        (utf16_be_bytes(text), SourceEncoding::Utf16Be),
    ] {
        let path = dir.file("lookalike.log", &bytes);
        let reader = reader(&path);
        let index = index_all(&reader, interval(1));
        let lookup = LineLookup::new(&index, &reader);
        let mut scanner = scanner();

        assert_eq!(index.line_count(), 2, "{encoding:?}");
        assert_eq!(
            must(lookup.line_span(&mut scanner, 1), "span 1"),
            Some(span(2, 14)),
            "{encoding:?}"
        );
        assert_eq!(
            must(lookup.line_span(&mut scanner, 2), "span 2"),
            Some(span(18, 30)),
            "{encoding:?}"
        );
    }
}

#[test]
fn utf16_byte_offsets_scroll_to_their_lines() {
    let dir = TempDir::new("utf16-scroll");
    // Bytes: BOM 0..2, "ab" 2..6, CR 6..8, LF 8..10, "cd" 10..14, LF 14..16,
    // "ef" 16..20.
    let path = dir.file("f.log", &utf16_le_bytes("ab\r\ncd\nef"));
    let reader = reader(&path);
    let resolved = detected(&reader);
    let mut scanner = scanner();

    for offset in 0..20_u64 {
        let (start, next) = match offset {
            0..10 => (2, BoundarySearch::Found(ByteOffset::new(10))),
            10..16 => (10, BoundarySearch::Found(ByteOffset::new(16))),
            _ => (16, BoundarySearch::EndOfSource),
        };
        let at = ByteOffset::new(offset);
        assert_eq!(
            must(
                scanner.line_start_containing(&reader, resolved, at, 100),
                "start"
            ),
            BoundarySearch::Found(ByteOffset::new(start)),
            "line containing offset {offset}"
        );
        assert_eq!(
            must(scanner.next_line_start(&reader, resolved, at, 100), "next"),
            next,
            "line after offset {offset}"
        );
    }

    let index = index_all(&reader, interval(1));
    let lookup = LineLookup::new(&index, &reader);
    for (offset, line) in [(2, 1), (7, 1), (8, 1), (9, 1), (10, 2), (15, 2), (16, 3)] {
        assert_eq!(
            must(
                lookup.line_number_at(&mut scanner, ByteOffset::new(offset)),
                "number"
            ),
            Some(line),
            "offset {offset}"
        );
    }
}

#[test]
fn a_line_feed_split_across_appends_completes_the_line() {
    let mut index = LineIndex::new(
        interval(1),
        resolve_encoding(EncodingChoice::Detect, UTF16_LE_BOM),
    );

    must(index.append(b"\xFF\xFEa\x00\x0A"), "append");
    assert_eq!(index.line_count(), 1);
    assert!(index.has_partial_line(), "half a line feed ends no line");

    must(index.append(b"\x00"), "append");
    assert_eq!(index.line_count(), 1);
    assert!(!index.has_partial_line());
}

#[test]
fn an_overridden_utf16_source_without_a_byte_order_mark_starts_at_zero() {
    let dir = TempDir::new("utf16-override");
    let mut bytes = utf16_le_bytes("one\ntwo");
    bytes.drain(..2);
    let path = dir.file("f.log", &bytes);
    let reader = reader(&path);
    let resolved = resolve_encoding(
        EncodingChoice::Override(SourceEncoding::Utf16Le),
        &bytes[..3],
    );
    let mut index = LineIndex::new(interval(1), resolved);
    must(
        build_index(&reader, &mut index, CHUNK, |_| ControlFlow::Continue(())),
        "build",
    );
    let lookup = LineLookup::new(&index, &reader);
    let mut scanner = scanner();

    assert_eq!(index.line_count(), 2);
    assert_eq!(
        must(lookup.line_span(&mut scanner, 1), "span 1"),
        Some(span(0, 6))
    );
    assert_eq!(
        must(lookup.line_span(&mut scanner, 2), "span 2"),
        Some(span(8, 14))
    );
}

#[test]
fn a_utf8_byte_order_mark_is_not_part_of_the_first_line() {
    let dir = TempDir::new("utf8-bom");
    let path = dir.file("f.log", b"\xEF\xBB\xBFab\ncd");
    let reader = reader(&path);
    let index = index_all(&reader, interval(1));
    let lookup = LineLookup::new(&index, &reader);
    let mut scanner = scanner();

    assert_eq!(index.line_count(), 2);
    assert_eq!(
        must(lookup.line_span(&mut scanner, 1), "span 1"),
        Some(span(3, 5))
    );
    assert_eq!(
        must(
            scanner.line_start_containing(&reader, detected(&reader), ByteOffset::new(4), 100),
            "start"
        ),
        BoundarySearch::Found(ByteOffset::new(3))
    );
    assert_eq!(
        must(
            scanner.line_start_containing(&reader, utf8(), ByteOffset::new(4), 100),
            "start without the mark"
        ),
        BoundarySearch::Found(ByteOffset::new(0)),
        "without a resolved mark the bytes are content"
    );
}
