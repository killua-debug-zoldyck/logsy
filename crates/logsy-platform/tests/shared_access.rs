//! A source open in Logsy must not obstruct its writer.

use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::os::windows::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

use logsy_platform::SourceFile;

/// Windows `FILE_SHARE_READ`: what a typical log writer allows others.
const WRITER_SHARES_READ_ONLY: u32 = 0x1;

struct TempDir(PathBuf);

impl TempDir {
    fn new(name: &str) -> Self {
        static COUNTER: AtomicU32 = AtomicU32::new(0);
        let unique = COUNTER.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "logsy-platform-share-{}-{name}-{unique}",
            std::process::id()
        ));
        fs::create_dir_all(&path)
            .unwrap_or_else(|error| panic!("cannot create {}: {error}", path.display()));
        Self(path)
    }

    fn file(&self, name: &str, contents: &[u8]) -> PathBuf {
        let path = self.0.join(name);
        fs::write(&path, contents)
            .unwrap_or_else(|error| panic!("cannot write {}: {error}", path.display()));
        path
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Opens `path` the way a typical logger does: append, sharing read only.
fn restrictive_writer(path: &Path) -> std::io::Result<File> {
    OpenOptions::new()
        .append(true)
        .share_mode(WRITER_SHARES_READ_ONLY)
        .open(path)
}

fn read_all(source: &SourceFile) -> Vec<u8> {
    let mut buf = vec![0_u8; 64];
    let read = source
        .read_at(&mut buf, 0)
        .unwrap_or_else(|error| panic!("read: {error}"));
    buf.truncate(read);
    buf
}

#[test]
fn a_writer_that_opens_later_can_append() {
    let dir = TempDir::new("append");
    let path = dir.file("app.log", b"first\n");
    let source = SourceFile::open(&path).unwrap();

    let mut writer = restrictive_writer(&path).unwrap();
    writer.write_all(b"second\n").unwrap();
    writer.flush().unwrap();

    assert_eq!(read_all(&source), b"first\nsecond\n");
}

#[test]
fn logsy_can_open_a_file_a_writer_already_holds() {
    let dir = TempDir::new("writer-first");
    let path = dir.file("app.log", b"held\n");
    let mut writer = restrictive_writer(&path).unwrap();

    let source = SourceFile::open(&path).unwrap();
    writer.write_all(b"more\n").unwrap();

    assert_eq!(read_all(&source), b"held\nmore\n");
}

#[test]
fn a_writer_can_truncate() {
    let dir = TempDir::new("truncate");
    let path = dir.file("app.log", b"old contents\n");
    let source = SourceFile::open(&path).unwrap();

    OpenOptions::new()
        .write(true)
        .truncate(true)
        .open(&path)
        .unwrap();

    assert_eq!(source.current_len().unwrap(), 0);
}

#[test]
fn a_writer_can_rotate_by_renaming_and_recreating() {
    let dir = TempDir::new("rotate");
    let path = dir.file("app.log", b"before rotation\n");
    let rotated = dir.0.join("app.log.1");
    let source = SourceFile::open(&path).unwrap();

    fs::rename(&path, &rotated).unwrap();
    fs::write(&path, b"after rotation\n").unwrap();

    assert_eq!(
        read_all(&source),
        b"before rotation\n",
        "handle follows the renamed file"
    );
    assert_eq!(fs::read(&path).unwrap(), b"after rotation\n");
}

#[test]
fn a_writer_can_delete() {
    let dir = TempDir::new("delete");
    let path = dir.file("app.log", b"doomed\n");
    let source = SourceFile::open(&path).unwrap();

    fs::remove_file(&path).unwrap();

    assert!(!path.exists(), "path is gone once deleted");
    assert_eq!(
        read_all(&source),
        b"doomed\n",
        "the open handle still reads its bytes"
    );
}
