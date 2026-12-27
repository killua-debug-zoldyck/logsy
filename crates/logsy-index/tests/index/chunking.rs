use logsy_index::{CheckpointInterval, LineIndex};

use crate::support::{must, utf8};

/// Appends `bytes` in chunks of `chunk_len`.
fn index_in_chunks(bytes: &[u8], chunk_len: usize, interval: CheckpointInterval) -> LineIndex {
    let mut index = LineIndex::new(interval, utf8());
    for chunk in bytes.chunks(chunk_len) {
        must(index.append(chunk), "append");
    }
    index
}

#[test]
fn chunk_boundaries_do_not_change_the_index() {
    let bytes = b"alpha\r\nbeta\n\ngamma\r\n\r\ndelta\repsilon\nzeta".repeat(37);
    let interval = CheckpointInterval::new(3).unwrap();
    let whole = index_in_chunks(&bytes, bytes.len(), interval);

    for chunk_len in [1, 2, 3, 5, 7, 64, 1000] {
        assert_eq!(
            index_in_chunks(&bytes, chunk_len, interval),
            whole,
            "chunk length {chunk_len}"
        );
    }
}

#[test]
fn appending_counts_bytes_and_lines_so_far() {
    let mut index = LineIndex::new(CheckpointInterval::new(2).unwrap(), utf8());

    index.append(b"one\ntw").unwrap();
    assert_eq!(index.indexed_bytes(), 6);
    assert_eq!(
        index.line_count(),
        2,
        "the partial line counts while it has bytes"
    );

    index.append(b"o\n").unwrap();
    assert_eq!(index.indexed_bytes(), 8);
    assert_eq!(index.line_count(), 2);
}
