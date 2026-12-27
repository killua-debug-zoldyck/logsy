//! Shared helpers: temporary folders, Windows test tools and shorthands.

use std::fmt::Display;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU32, Ordering};

use logsy_app::{FolderOutcome, FolderSources, open_folder};
use logsy_io::ReadLimits;
use logsy_model::CancellationToken;
use logsy_platform::{FileMask, WalkOptions};

/// The well-known SID of the Everyone group, for `icacls`.
const EVERYONE: &str = "*S-1-1-0";

pub fn must<T, E: Display>(result: Result<T, E>) -> T {
    result.unwrap_or_else(|error| panic!("{error}"))
}

/// A temporary folder, removed when dropped.
pub struct Folder(pub PathBuf);

impl Folder {
    pub fn new() -> Self {
        static COUNTER: AtomicU32 = AtomicU32::new(0);
        let path = std::env::temp_dir().join(format!(
            "logsy-app-folder-{}-{}",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::Relaxed)
        ));
        must(fs::create_dir(&path));
        Self(path)
    }

    pub fn file(&self, relative: impl AsRef<Path>, contents: &[u8]) -> PathBuf {
        let path = self.0.join(relative);
        if let Some(parent) = path.parent() {
            must(fs::create_dir_all(parent));
        }
        must(fs::write(&path, contents));
        path
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

pub fn options(include: &[&str], recursive: bool, max_files: usize) -> WalkOptions {
    let include = include
        .iter()
        .map(|mask| must(FileMask::new(mask)))
        .collect();
    must(WalkOptions::new(include, Vec::new(), recursive, max_files))
}

/// Opens `folder` without cancelling.
pub fn open(folder: &Folder, options: &WalkOptions) -> FolderSources {
    let never = CancellationToken::new();
    let outcome = open_folder(&folder.0, options, ReadLimits::default(), &never, |_| {});
    match must(outcome) {
        FolderOutcome::Completed(sources) => sources,
        FolderOutcome::Cancelled => panic!("nothing cancelled it"),
    }
}

/// The opened paths relative to `folder`, with `/` separators.
pub fn names(folder: &Folder, opened: &FolderSources) -> Vec<String> {
    opened
        .sources
        .iter()
        .map(|source| {
            must(source.reader.path().strip_prefix(&folder.0))
                .to_string_lossy()
                .replace('\\', "/")
        })
        .collect()
}

pub fn junction(link: &Path, target: &Path) {
    let status = must(
        Command::new("cmd")
            .args(["/C", "mklink", "/J"])
            .arg(link)
            .arg(target)
            .status(),
    );
    assert!(status.success(), "mklink /J failed: {status}");
}

fn icacls(path: &Path, args: &[&str]) {
    let status = must(Command::new("icacls").arg(path).args(args).status());
    assert!(status.success(), "icacls {args:?} failed: {status}");
}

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
