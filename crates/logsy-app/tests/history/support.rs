//! Shared helpers: a temporary folder and a history of one source.

use std::fmt::Display;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU32, Ordering};

use logsy_model::{FileGeneration, SourceId};

pub const A: SourceId = SourceId::from_raw(1);
pub const B: SourceId = SourceId::from_raw(2);
pub const C: SourceId = SourceId::from_raw(3);

pub fn must<T, E: Display>(result: Result<T, E>) -> T {
    result.unwrap_or_else(|error| panic!("{error}"))
}

pub fn generation(raw: u32) -> FileGeneration {
    FileGeneration::from_raw(raw)
}

/// A temporary folder, removed when dropped.
pub struct Folder(pub PathBuf);

impl Folder {
    pub fn new() -> Self {
        static COUNTER: AtomicU32 = AtomicU32::new(0);
        let path = std::env::temp_dir().join(format!(
            "logsy-app-history-{}-{}",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::Relaxed)
        ));
        must(fs::create_dir(&path));
        Self(path)
    }

    pub fn file(&self, name: &str, contents: &str) -> PathBuf {
        let path = self.0.join(name);
        must(fs::write(&path, contents));
        path
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// The well-known SID of the Everyone group, for `icacls`.
const EVERYONE: &str = "*S-1-1-0";

/// Denies everyone reading `path` until dropped.
pub struct DenyReading<'a>(&'a Path);

impl<'a> DenyReading<'a> {
    pub fn new(path: &'a Path) -> Self {
        icacls(path, &["/deny", &format!("{EVERYONE}:(RD)")]);
        Self(path)
    }
}

impl Drop for DenyReading<'_> {
    fn drop(&mut self) {
        icacls(self.0, &["/remove:d", EVERYONE]);
    }
}

fn icacls(path: &Path, args: &[&str]) {
    let status = must(Command::new("icacls").arg(path).args(args).status());
    assert!(status.success(), "icacls {args:?} failed: {status}");
}
