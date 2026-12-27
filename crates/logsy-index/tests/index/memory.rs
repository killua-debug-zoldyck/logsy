use logsy_index::{CheckpointInterval, LineIndex};

use crate::support::utf8;

/// The worst case for a line index: every byte is a line terminator.
#[test]
fn fifty_million_lines_use_under_one_megabyte_with_the_default_interval() {
    let mut index = LineIndex::new(CheckpointInterval::default(), utf8());
    let chunk = vec![b'\n'; 1 << 20];
    let lines = 50_000_000_u64;
    let mut remaining = lines;
    while remaining > 0 {
        let take = remaining.min(chunk.len() as u64) as usize;
        index.append(&chunk[..take]).unwrap();
        remaining -= take as u64;
    }

    assert_eq!(index.line_count(), lines);
    // A 10 GB log at about 200 bytes per line has about 50 million lines
    // (docs/how-it-works/architecture.html); the target for the whole reader is 250 MB.
    assert!(
        index.heap_bytes() < 1024 * 1024,
        "heap bytes: {}",
        index.heap_bytes()
    );
}

#[test]
fn memory_grows_with_lines_divided_by_the_interval() {
    let mut index = LineIndex::new(CheckpointInterval::new(100).unwrap(), utf8());
    index.append(&b"0123456789\n".repeat(100_000)).unwrap();

    // 100,000 lines / 100 = 1,000 checkpoints of 8 bytes; allow for Vec
    // growth doubling.
    assert!(
        index.heap_bytes() <= 2 * 1_001 * 8,
        "heap bytes: {}",
        index.heap_bytes()
    );
    assert!(index.heap_bytes() >= 1_000 * 8);
}
