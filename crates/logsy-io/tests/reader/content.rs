use logsy_io::{PositionedReader, ReadLimits};
use logsy_model::{ByteOffset, ByteSpan};

use crate::support::{TempDir, generated_fixture, must, open};

fn span(start: u64, end: u64) -> ByteSpan {
    must(
        ByteSpan::new(ByteOffset::new(start), ByteOffset::new(end)),
        "span",
    )
}

#[test]
fn read_at_returns_the_bytes_on_disk_at_many_offsets() {
    let dir = TempDir::new("offsets");
    let (path, expected) = generated_fixture(&dir, 256 * 1024);
    let reader = open(&path);
    let mut buf = vec![0_u8; 1000];

    for offset in (0..expected.len()).step_by(997) {
        let read = reader
            .read_at(ByteOffset::new(offset as u64), &mut buf)
            .unwrap();
        let end = (offset + buf.len()).min(expected.len());
        assert_eq!(read, end - offset, "byte count at offset {offset}");
        assert_eq!(
            &buf[..read],
            &expected[offset..end],
            "bytes at offset {offset}"
        );
    }
}

#[test]
fn sequential_chunks_reconstruct_the_file_for_any_chunk_size() {
    let dir = TempDir::new("chunks");
    let (path, expected) = generated_fixture(&dir, 128 * 1024);
    let reader = open(&path);

    for chunk_len in [1, 7, 4096, 65_536, 1 << 20] {
        let mut buf = vec![0_u8; chunk_len];
        let mut rebuilt = Vec::with_capacity(expected.len());
        let mut offset = 0_u64;
        loop {
            let read = reader.read_at(ByteOffset::new(offset), &mut buf).unwrap();
            if read == 0 {
                break;
            }
            rebuilt.extend_from_slice(&buf[..read]);
            offset += read as u64;
        }
        assert_eq!(rebuilt, expected, "chunk length {chunk_len}");
    }
}

#[test]
fn read_span_returns_exactly_the_span() {
    let dir = TempDir::new("span");
    let (path, expected) = generated_fixture(&dir, 64 * 1024);
    let reader = open(&path);
    let mut out = Vec::new();

    let read = reader.read_span(span(1_000, 5_321), &mut out).unwrap();

    assert_eq!(read, span(1_000, 5_321));
    assert_eq!(out, &expected[1_000..5_321]);
}

#[test]
fn read_span_replaces_previous_buffer_contents() {
    let dir = TempDir::new("reuse");
    let path = dir.file("small.log", b"first line\nsecond line\n");
    let reader = open(&path);
    let mut out = b"stale bytes from an earlier read".to_vec();

    reader.read_span(span(11, 17), &mut out).unwrap();

    assert_eq!(out, b"second");
}

#[test]
fn reports_the_path_and_current_length() {
    let dir = TempDir::new("length");
    let path = dir.file("len.log", b"twelve bytes");
    let reader = PositionedReader::open(&path, ReadLimits::default()).unwrap();

    assert_eq!(reader.path(), path.as_path());
    assert_eq!(reader.current_len().unwrap(), 12);
}

#[test]
fn current_len_follows_a_growing_file() {
    let dir = TempDir::new("grow");
    let path = dir.file("grow.log", b"abc");
    let reader = open(&path);

    std::fs::write(&path, b"abcdef").unwrap();

    assert_eq!(reader.current_len().unwrap(), 6);
    let mut buf = [0_u8; 3];
    assert_eq!(reader.read_at(ByteOffset::new(3), &mut buf).unwrap(), 3);
    assert_eq!(&buf, b"def");
}
