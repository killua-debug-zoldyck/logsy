//! Appended bytes are delivered exactly once, in order, in bounded reads.

use logsy_io::{
    AppendReader, Appended, EncodingChoice, ReadLimits, detect_source_encoding, resolve_encoding,
};
use logsy_model::ByteOffset;

use crate::support::{GrowingLog, drain, must};

fn utf8_reader(start: u64, max_read: usize) -> AppendReader {
    AppendReader::new(
        resolve_encoding(EncodingChoice::Detect, b""),
        ByteOffset::new(start),
        must(ReadLimits::new(max_read), "limits"),
    )
}

#[test]
fn every_appended_byte_is_delivered_once_and_in_order() {
    let mut log = GrowingLog::new("once", b"existing\n");
    let reader = log.reader();
    let mut append = utf8_reader(9, 1024 * 1024);
    let mut expected = Vec::new();
    let mut delivered = Vec::new();

    for round in 0..50_usize {
        let chunk = format!("line {round} {}\n", "x".repeat(round * 7)).into_bytes();
        // Split each append in two writes, and poll between them.
        let (first, second) = chunk.split_at(chunk.len() / 2);
        log.append(first);
        delivered.extend(drain(&mut append, &reader).0);
        log.append(second);
        delivered.extend(drain(&mut append, &reader).0);
        expected.extend_from_slice(&chunk);
    }

    let mut next = 9;
    let mut seen = Vec::new();
    for (span, bytes) in &delivered {
        assert_eq!(span.start().get(), next, "contiguous, no gap or overlap");
        assert_eq!(span.len(), bytes.len() as u64);
        next = span.end().get();
        seen.extend_from_slice(bytes);
    }
    assert_eq!(seen, expected);
    assert_eq!(
        append.position(),
        ByteOffset::new(9 + expected.len() as u64)
    );
}

#[test]
fn nothing_new_is_reported_without_moving() {
    let log = GrowingLog::new("nothing", b"abc");
    let reader = log.reader();
    let mut append = utf8_reader(3, 1024);

    let polled = must(append.poll(&reader), "poll");

    assert!(
        matches!(polled, Appended::Nothing { held_back: 0 }),
        "got {polled:?}"
    );
    assert_eq!(append.position(), ByteOffset::new(3));
}

#[test]
fn a_large_append_arrives_in_reads_of_at_most_the_limit() {
    let mut log = GrowingLog::new("large", b"");
    let reader = log.reader();
    let mut append = utf8_reader(0, 4096);
    let block: Vec<u8> = (0..100_000_u32)
        .map(|index| b"abcdefghij\n"[index as usize % 11])
        .collect();
    log.append(&block);

    let (delivered, held_back) = drain(&mut append, &reader);

    assert_eq!(held_back, 0);
    assert!(delivered.len() >= 100_000 / 4096);
    assert!(delivered.iter().all(|(span, _)| span.len() <= 4096));
    let joined: Vec<u8> = delivered.into_iter().flat_map(|(_, bytes)| bytes).collect();
    assert_eq!(joined, block);
}

#[test]
fn a_source_that_shrinks_is_reported_and_the_position_kept() {
    let mut log = GrowingLog::new("shrink", b"");
    let reader = log.reader();
    let mut append = utf8_reader(0, 1024);
    log.append(b"0123456789");
    let _ = drain(&mut append, &reader);
    must(
        std::fs::OpenOptions::new()
            .write(true)
            .truncate(true)
            .open(&log.path),
        "truncate",
    );

    let polled = must(append.poll(&reader), "poll");

    assert!(
        matches!(polled, Appended::Shrunk { position, len: 0 } if position.get() == 10),
        "got {polled:?}"
    );
    assert_eq!(append.position(), ByteOffset::new(10));
}

#[test]
fn a_new_utf16_source_is_followed_from_after_its_byte_order_mark() {
    let mut bom = vec![0xFF, 0xFE];
    bom.extend(crate::support::utf16_le("first\n"));
    let mut log = GrowingLog::new("utf16", &bom);
    let reader = log.reader();
    let encoding = must(
        detect_source_encoding(&reader, EncodingChoice::Detect),
        "detect",
    );
    let mut append = AppendReader::new(encoding, encoding.content_start, ReadLimits::default());

    log.append(&crate::support::utf16_le("second\n"));
    let (delivered, _) = drain(&mut append, &reader);

    let text: Vec<String> = delivered
        .iter()
        .map(|(span, bytes)| {
            logsy_io::decode(encoding.encoding, bytes, span.start())
                .text()
                .to_owned()
        })
        .collect();
    assert_eq!(text.concat(), "first\nsecond\n");
    assert_eq!(delivered[0].0.start().get(), 2);
}
