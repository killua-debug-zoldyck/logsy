//! File IDs (`FILE_ID_INFO`): one file keeps its ID, a replacement at
//! the same path has another, and a same-size replacement that the size and
//! timestamp heuristics cannot see is detected exactly.

use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};

use logsy_platform::{IdentityQuality, PathIdentity, SourceFile, check_path_identity};

struct TempDir(PathBuf);

impl TempDir {
    fn new(name: &str) -> Self {
        static COUNTER: AtomicU32 = AtomicU32::new(0);
        let unique = COUNTER.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "logsy-platform-file-id-{}-{name}-{unique}",
            std::process::id()
        ));
        fs::create_dir_all(&path)
            .unwrap_or_else(|error| panic!("cannot create {}: {error}", path.display()));
        Self(path)
    }

    fn file(&self, name: &str, bytes: &[u8]) -> PathBuf {
        let path = self.0.join(name);
        fs::write(&path, bytes).unwrap_or_else(|error| panic!("write: {error}"));
        path
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn open(path: &std::path::Path) -> SourceFile {
    SourceFile::open(path).unwrap_or_else(|error| panic!("open: {error}"))
}

#[test]
fn two_handles_of_one_local_file_have_the_same_id() {
    let dir = TempDir::new("same");
    let path = dir.file("app.log", b"line\n");

    let first = open(&path)
        .file_id()
        .unwrap_or_else(|error| panic!("{error}"));
    let second = open(&path)
        .file_id()
        .unwrap_or_else(|error| panic!("{error}"));

    assert!(first.is_some(), "NTFS provides file IDs");
    assert_eq!(first, second);
}

#[test]
fn a_replacement_has_another_id() {
    let dir = TempDir::new("other");
    let path = dir.file("app.log", b"line\n");
    let before = open(&path)
        .file_id()
        .unwrap_or_else(|error| panic!("{error}"));
    let next = dir.file("app.log.tmp", b"line\n");

    fs::rename(&next, &path).unwrap_or_else(|error| panic!("replace: {error}"));

    let after = open(&path)
        .file_id()
        .unwrap_or_else(|error| panic!("{error}"));
    assert_ne!(before, after);
}

#[test]
fn a_same_size_replacement_is_detected_exactly() {
    // Same length, written within the same instant: the heuristics' blind
    // spot. File IDs tell the files apart.
    for round in 0..20 {
        let dir = TempDir::new("same-size");
        let path = dir.file("app.log", b"aaaa\n");
        let file = open(&path);
        let next = dir.file("app.log.tmp", b"bbbb\n");
        fs::rename(&next, &path).unwrap_or_else(|error| panic!("replace: {error}"));

        let check = check_path_identity(&file, &path).unwrap_or_else(|error| panic!("{error}"));

        assert_eq!(check.identity, PathIdentity::Replaced, "round {round}");
        assert_eq!(check.quality, IdentityQuality::Exact, "round {round}");
    }
}
