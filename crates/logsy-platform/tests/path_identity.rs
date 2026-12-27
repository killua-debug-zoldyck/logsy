//! Whether a path still names the file Logsy has open, by size and
//! timestamp heuristics.

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

use logsy_platform::{
    FileSnapshot, IdentityQuality, PathIdentity, SourceFile, check_path_identity,
};

struct TempDir(PathBuf);

impl TempDir {
    fn new(name: &str) -> Self {
        static COUNTER: AtomicU32 = AtomicU32::new(0);
        let unique = COUNTER.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "logsy-platform-identity-{}-{name}-{unique}",
            std::process::id()
        ));
        fs::create_dir_all(&path)
            .unwrap_or_else(|error| panic!("cannot create {}: {error}", path.display()));
        Self(path)
    }

    fn path(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn write(path: &Path, bytes: &[u8]) {
    fs::write(path, bytes).unwrap_or_else(|error| panic!("write {}: {error}", path.display()));
}

fn append(path: &Path, bytes: &[u8]) {
    let mut file = OpenOptions::new()
        .append(true)
        .open(path)
        .unwrap_or_else(|error| panic!("open {}: {error}", path.display()));
    file.write_all(bytes)
        .unwrap_or_else(|error| panic!("append {}: {error}", path.display()));
}

fn open(path: &Path) -> SourceFile {
    SourceFile::open(path).unwrap_or_else(|error| panic!("open {}: {error}", path.display()))
}

fn identity(file: &SourceFile, path: &Path) -> PathIdentity {
    check_path_identity(file, path)
        .unwrap_or_else(|error| panic!("identity: {error}"))
        .identity
}

#[test]
fn an_unchanged_or_growing_file_is_the_same() {
    let dir = TempDir::new("same");
    let path = dir.path("app.log");
    write(&path, b"one\n");
    let file = open(&path);

    assert_eq!(identity(&file, &path), PathIdentity::Same);
    append(&path, b"two\n");
    assert_eq!(identity(&file, &path), PathIdentity::Same);
}

#[test]
fn a_rotated_file_is_replaced_even_with_a_tunnelled_creation_time() {
    // Renaming the file away and creating a new one at once is the usual
    // rotation; NTFS may give the new file the old one's creation time
    // ("tunnelling"), so the sizes must tell them apart.
    let dir = TempDir::new("rotation");
    let path = dir.path("app.log");
    write(&path, b"old line one\nold line two\n");
    let file = open(&path);

    fs::rename(&path, dir.path("app.log.1")).unwrap_or_else(|error| panic!("rotate: {error}"));
    write(&path, b"new\n");

    assert_eq!(identity(&file, &path), PathIdentity::Replaced);
}

#[test]
fn a_file_replaced_by_rename_is_replaced() {
    let dir = TempDir::new("replace");
    let path = dir.path("app.log");
    write(&path, b"short\n");
    let file = open(&path);
    let next = dir.path("app.log.tmp");
    write(&next, b"a different and longer file\n");

    fs::rename(&next, &path).unwrap_or_else(|error| panic!("replace: {error}"));

    assert_eq!(identity(&file, &path), PathIdentity::Replaced);
}

#[test]
fn a_path_with_no_file_is_missing() {
    let dir = TempDir::new("missing");
    let path = dir.path("app.log");
    write(&path, b"line\n");
    let file = open(&path);

    fs::rename(&path, dir.path("app.log.1")).unwrap_or_else(|error| panic!("rotate: {error}"));

    assert_eq!(identity(&file, &path), PathIdentity::Missing);
}

#[test]
fn snapshots_report_length_and_times() {
    let dir = TempDir::new("snapshot");
    let path = dir.path("app.log");
    write(&path, b"12345");
    let file = open(&path);

    let by_handle = file
        .snapshot()
        .unwrap_or_else(|error| panic!("snapshot: {error}"));
    let by_path = FileSnapshot::of_path(&path).unwrap_or_else(|error| panic!("of path: {error}"));

    assert_eq!(by_handle.len, 5);
    assert_eq!(by_path, Some(by_handle));
    assert!(by_handle.created.is_some() && by_handle.modified.is_some());
    assert_eq!(
        FileSnapshot::of_path(&dir.path("absent.log")).ok(),
        Some(None)
    );
}

#[test]
fn a_local_ntfs_check_is_exact() {
    let dir = TempDir::new("quality");
    let path = dir.path("app.log");
    write(&path, b"line\n");
    let file = open(&path);

    let check = check_path_identity(&file, &path).unwrap_or_else(|error| panic!("{error}"));

    assert_eq!(check.identity, PathIdentity::Same);
    assert_eq!(check.quality, IdentityQuality::Exact);
}
