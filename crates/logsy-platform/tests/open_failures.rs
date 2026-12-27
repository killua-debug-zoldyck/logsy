//! Open failures are classified so the user gets an actionable message
//!.

use std::fs::{self, OpenOptions};
use std::os::windows::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU32, Ordering};

use logsy_platform::{OpenFailure, SourceFile};

/// Windows share mode 0: no other handle may open the file.
const SHARE_NOTHING: u32 = 0;
/// The well-known SID of the Everyone group, for `icacls`.
const EVERYONE: &str = "*S-1-1-0";

struct TempDir(PathBuf);

impl TempDir {
    fn new(name: &str) -> Self {
        static COUNTER: AtomicU32 = AtomicU32::new(0);
        let unique = COUNTER.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "logsy-platform-open-{}-{name}-{unique}",
            std::process::id()
        ));
        fs::create_dir_all(&path)
            .unwrap_or_else(|error| panic!("cannot create {}: {error}", path.display()));
        Self(path)
    }

    fn file(&self, name: &str) -> PathBuf {
        let path = self.0.join(name);
        fs::write(&path, b"contents")
            .unwrap_or_else(|error| panic!("cannot write {}: {error}", path.display()));
        path
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn failure(path: &Path) -> OpenFailure {
    match SourceFile::open(path) {
        Ok(_) => panic!("{} opened unexpectedly", path.display()),
        Err(error) => OpenFailure::classify(path, &error),
    }
}

fn icacls(path: &Path, args: &[&str]) {
    let status = Command::new("icacls")
        .arg(path)
        .args(args)
        .status()
        .unwrap_or_else(|error| panic!("cannot run icacls: {error}"));
    assert!(status.success(), "icacls {args:?} failed: {status}");
}

#[test]
fn a_missing_file_is_not_found() {
    let dir = TempDir::new("missing");
    assert_eq!(failure(&dir.0.join("absent.log")), OpenFailure::NotFound);
}

#[test]
fn a_file_in_a_missing_folder_is_not_found() {
    let dir = TempDir::new("missing-folder");
    assert_eq!(
        failure(&dir.0.join("absent").join("app.log")),
        OpenFailure::NotFound
    );
}

#[test]
fn a_folder_is_reported_as_a_folder() {
    let dir = TempDir::new("folder");
    assert_eq!(failure(&dir.0), OpenFailure::IsDirectory);
}

#[test]
fn a_file_held_exclusively_is_in_use() {
    let dir = TempDir::new("in-use");
    let path = dir.file("app.log");
    let _holder = OpenOptions::new()
        .read(true)
        .write(true)
        .share_mode(SHARE_NOTHING)
        .open(&path)
        .unwrap();

    assert_eq!(failure(&path), OpenFailure::InUse);
}

#[test]
fn a_file_whose_permissions_deny_reading_is_access_denied() {
    let dir = TempDir::new("denied");
    let path = dir.file("app.log");
    icacls(&path, &["/deny", &format!("{EVERYONE}:(R)")]);

    let result = SourceFile::open(&path);

    icacls(&path, &["/remove:d", EVERYONE]);
    let error = result.unwrap_err();
    assert_eq!(
        OpenFailure::classify(&path, &error),
        OpenFailure::AccessDenied
    );
}

#[test]
fn other_errors_are_other() {
    let error = std::io::Error::other("something unexpected");
    assert_eq!(
        OpenFailure::classify(Path::new("x.log"), &error),
        OpenFailure::Other
    );
}
