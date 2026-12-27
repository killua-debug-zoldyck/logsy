//! Shared helpers for recent-files tests.

use std::fmt::Display;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

use logsy_platform::{
    RecentFiles, RecentFilesError, RecentFilesLimit, RecentFilesOrigin, load_recent_files,
};

pub fn must<T, E: Display>(result: Result<T, E>) -> T {
    result.unwrap_or_else(|error| panic!("{error}"))
}

/// A temporary folder, removed when dropped.
pub struct Folder(pub PathBuf);

impl Folder {
    pub fn new() -> Self {
        static COUNTER: AtomicU32 = AtomicU32::new(0);
        let path = std::env::temp_dir().join(format!(
            "logsy-platform-recent-{}-{}",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::Relaxed)
        ));
        must(fs::create_dir(&path));
        Self(path)
    }

    pub fn recent(&self) -> PathBuf {
        self.0.join("recent.toml")
    }

    /// The names of the files in the folder, sorted.
    pub fn names(&self) -> Vec<String> {
        let mut names: Vec<_> = must(fs::read_dir(&self.0))
            .map(|entry| must(entry).file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

pub fn limit(max: usize) -> RecentFilesLimit {
    must(RecentFilesLimit::new(max))
}

/// A list with `paths` used in this order, so the last is the most recent.
pub fn used(max: usize, paths: &[&str]) -> RecentFiles {
    let mut recent = RecentFiles::new(limit(max));
    for path in paths {
        must(recent.used(Path::new(path)));
    }
    recent
}

/// The paths, most recent first.
pub fn paths(recent: &RecentFiles) -> Vec<String> {
    recent
        .iter()
        .map(|path| path.to_string_lossy().into_owned())
        .collect()
}

/// Loads a list that must be there.
pub fn loaded(path: &Path) -> RecentFiles {
    let loaded = load_recent_files(path, RecentFilesLimit::default());
    assert!(
        matches!(loaded.origin, RecentFilesOrigin::File),
        "{:?}",
        loaded.origin
    );
    loaded.files
}

/// Loads a file that must be unusable: the list is empty, and the reason is
/// returned.
pub fn unusable(path: &Path) -> RecentFilesError {
    let loaded = load_recent_files(path, RecentFilesLimit::default());
    assert_eq!(loaded.files.iter().count(), 0);
    match loaded.origin {
        RecentFilesOrigin::Unusable(error) => error,
        other => panic!("expected an unusable file, got {other:?}"),
    }
}
