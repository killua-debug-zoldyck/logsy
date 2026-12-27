//! Shared helpers for workspace tests.

use std::fmt::Display;
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};

use logsy_workspace::{DocumentKind, IfPresent, Workspace};

pub fn must<T, E: Display>(result: Result<T, E>) -> T {
    result.unwrap_or_else(|error| panic!("{error}"))
}

/// A temporary folder, removed when dropped.
pub struct Folder(pub PathBuf);

impl Folder {
    pub fn new() -> Self {
        static COUNTER: AtomicU32 = AtomicU32::new(0);
        let path = std::env::temp_dir().join(format!(
            "logsy-workspace-store-{}-{}",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::Relaxed)
        ));
        must(fs::create_dir(&path));
        Self(path)
    }

    pub fn workspace(&self) -> PathBuf {
        self.0.join("incident.logsy")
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

/// Saves a search profile that must not exist yet.
pub fn add(workspace: &mut Workspace, name: &str, text: &str) {
    must(workspace.save_document(DocumentKind::SearchProfile, name, text, IfPresent::Refuse));
}

pub fn search(workspace: &Workspace, name: &str) -> Option<String> {
    must(workspace.document(DocumentKind::SearchProfile, name))
}
