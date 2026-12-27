//! Reads beyond 4 GiB, using a sparse file so no disk space is consumed.

use std::fs::OpenOptions;
use std::io::{Seek, SeekFrom, Write};
use std::path::Path;
use std::process::Command;

use logsy_model::{ByteOffset, ByteSpan};

use crate::support::{TempDir, must, open};

const FOUR_GIB: u64 = 1 << 32;

/// Marks `path` sparse, so extending it allocates no clusters. Fails the test
/// rather than falling back to a dense multi-gigabyte file.
fn make_sparse(path: &Path) {
    let status = must(
        Command::new("fsutil")
            .args(["sparse", "setflag"])
            .arg(path)
            .status(),
        "run fsutil",
    );
    assert!(status.success(), "fsutil sparse setflag failed: {status}");
}

fn sparse_file_with_marker(dir: &TempDir, marker_offset: u64, marker: &[u8]) -> std::path::PathBuf {
    let path = dir.file("sparse.log", b"start");
    make_sparse(&path);
    let mut file = must(
        OpenOptions::new().write(true).open(&path),
        "open sparse file",
    );
    must(file.seek(SeekFrom::Start(marker_offset)), "seek to marker");
    must(file.write_all(marker), "write marker");
    path
}

#[test]
fn reads_bytes_beyond_four_gibibytes() {
    let dir = TempDir::new("beyond-4g");
    let marker_offset = FOUR_GIB + 1_000_003;
    let path = sparse_file_with_marker(&dir, marker_offset, b"MARKER");
    let reader = open(&path);
    let mut buf = [0_u8; 6];

    assert_eq!(reader.current_len().unwrap(), marker_offset + 6);
    assert_eq!(
        reader
            .read_at(ByteOffset::new(marker_offset), &mut buf)
            .unwrap(),
        6
    );
    assert_eq!(&buf, b"MARKER");
}

#[test]
fn a_span_crossing_the_four_gibibyte_boundary_is_read_whole() {
    let dir = TempDir::new("cross-4g");
    let path = sparse_file_with_marker(&dir, FOUR_GIB - 3, b"abcdef");
    let reader = open(&path);
    let span = ByteSpan::new(ByteOffset::new(FOUR_GIB - 3), ByteOffset::new(FOUR_GIB + 3)).unwrap();
    let mut out = Vec::new();

    assert_eq!(reader.read_span(span, &mut out).unwrap(), span);
    assert_eq!(out, b"abcdef");
}
