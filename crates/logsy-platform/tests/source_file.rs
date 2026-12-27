//! Behaviour of the read-only source file handle.

use std::fs;
use std::io::ErrorKind;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};

use logsy_platform::SourceFile;

/// A file path under a fresh directory that is removed when dropped.
struct TempFile {
    dir: PathBuf,
    path: PathBuf,
}

impl TempFile {
    fn with_contents(name: &str, contents: &[u8]) -> Self {
        static COUNTER: AtomicU32 = AtomicU32::new(0);
        let unique = COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "logsy-platform-test-{}-{name}-{unique}",
            std::process::id()
        ));
        fs::create_dir_all(&dir)
            .unwrap_or_else(|error| panic!("cannot create {}: {error}", dir.display()));
        let path = dir.join("source.log");
        fs::write(&path, contents)
            .unwrap_or_else(|error| panic!("cannot write {}: {error}", path.display()));
        Self { dir, path }
    }
}

impl Drop for TempFile {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

#[test]
fn reads_bytes_at_an_offset() {
    let file = TempFile::with_contents("offset", b"0123456789");
    let source = SourceFile::open(&file.path).unwrap();
    let mut buf = [0_u8; 4];

    let read = source.read_at(&mut buf, 3).unwrap();

    assert_eq!(read, 4);
    assert_eq!(&buf, b"3456");
}

#[test]
fn positioned_reads_do_not_depend_on_previous_reads() {
    let file = TempFile::with_contents("independent", b"abcdefghij");
    let source = SourceFile::open(&file.path).unwrap();
    let mut first = [0_u8; 3];
    let mut second = [0_u8; 3];

    source.read_at(&mut first, 7).unwrap();
    source.read_at(&mut second, 0).unwrap();

    assert_eq!(&first, b"hij");
    assert_eq!(&second, b"abc");
}

#[test]
fn reading_at_or_past_end_returns_zero_bytes() {
    let file = TempFile::with_contents("eof", b"abc");
    let source = SourceFile::open(&file.path).unwrap();
    let mut buf = [0_u8; 8];

    assert_eq!(source.read_at(&mut buf, 3).unwrap(), 0);
    assert_eq!(source.read_at(&mut buf, 1_000).unwrap(), 0);
}

#[test]
fn offsets_beyond_the_largest_windows_file_offset_read_nothing() {
    let file = TempFile::with_contents("huge-offset", b"abc");
    let source = SourceFile::open(&file.path).unwrap();
    let mut buf = [0_u8; 8];

    assert_eq!(source.read_at(&mut buf, i64::MAX as u64).unwrap(), 0);
    assert_eq!(source.read_at(&mut buf, i64::MAX as u64 + 1).unwrap(), 0);
    assert_eq!(source.read_at(&mut buf, u64::MAX).unwrap(), 0);
}

#[test]
fn reports_the_current_length() {
    let file = TempFile::with_contents("len", b"hello");
    let source = SourceFile::open(&file.path).unwrap();

    assert_eq!(source.current_len().unwrap(), 5);
}

#[test]
fn opens_a_read_only_file_because_it_never_requests_write_access() {
    let file = TempFile::with_contents("readonly", b"data");
    let original = fs::metadata(&file.path).unwrap().permissions();
    let mut read_only = original.clone();
    read_only.set_readonly(true);
    fs::set_permissions(&file.path, read_only).unwrap();

    let opened = SourceFile::open(&file.path);

    fs::set_permissions(&file.path, original).unwrap();
    assert!(opened.is_ok(), "read-only file should open: {opened:?}");
}

#[test]
fn opening_a_missing_file_fails_and_creates_nothing() {
    let file = TempFile::with_contents("missing", b"");
    let missing = file.dir.join("absent.log");

    let error = SourceFile::open(&missing).unwrap_err();

    assert_eq!(error.kind(), ErrorKind::NotFound);
    assert!(!missing.exists());
}

#[test]
fn source_file_can_be_shared_between_threads() {
    fn assert_send_sync<T: Send + Sync>() {}
    assert_send_sync::<SourceFile>();
}
