//! Shared helpers: a folder of logs, and sources saved from them.

use std::fmt::Display;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU32, Ordering};

use logsy_app::{ReopenOutcome, ReopenedSource, restore_source};
use logsy_io::{EncodingChoice, PositionedReader, ReadError, ReadLimits, SourceEvidence};
use logsy_model::{CancellationToken, FileGeneration};
use logsy_workspace::SavedSource;

pub fn must<T, E: Display>(result: Result<T, E>) -> T {
    result.unwrap_or_else(|error| panic!("{error}"))
}

/// A temporary folder, removed when dropped.
pub struct Folder(pub PathBuf);

impl Folder {
    pub fn new() -> Self {
        static COUNTER: AtomicU32 = AtomicU32::new(0);
        let path = std::env::temp_dir().join(format!(
            "logsy-app-investigation-{}-{}",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::Relaxed)
        ));
        must(fs::create_dir(&path));
        Self(path)
    }

    /// Writes a log and saves it as a source at generation 4.
    pub fn saved(&self, name: &str, contents: &str) -> SavedSource {
        let path = self.0.join(name);
        must(fs::write(&path, contents));
        let reader = must(PositionedReader::open(&path, ReadLimits::default()));
        SavedSource {
            label: name.to_owned(),
            encoding: EncodingChoice::Detect,
            profile: None,
            time_zone: None,
            reference_year: None,
            generation: generation(4),
            evidence: Some(must(SourceEvidence::of(&reader))),
            path,
        }
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

pub fn generation(raw: u32) -> FileGeneration {
    FileGeneration::from_raw(raw)
}

pub fn try_restore(saved: &SavedSource) -> Result<ReopenOutcome, ReadError> {
    restore_source(saved, ReadLimits::default(), &CancellationToken::new())
}

pub fn restore(saved: &SavedSource) -> ReopenedSource {
    match must(try_restore(saved)) {
        ReopenOutcome::Reopened(source) => source,
        ReopenOutcome::Cancelled => panic!("nothing cancelled it"),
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
