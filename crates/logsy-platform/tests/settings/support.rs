//! Shared helpers for settings tests.

use std::fmt::Display;
use std::fs;
use std::num::NonZeroU64;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU32, Ordering};

use logsy_platform::{Settings, SettingsError, SettingsOrigin, load_settings};

pub fn must<T, E: Display>(result: Result<T, E>) -> T {
    result.unwrap_or_else(|error| panic!("{error}"))
}

/// A temporary folder, removed when dropped.
pub struct Folder(pub PathBuf);

impl Folder {
    pub fn new() -> Self {
        static COUNTER: AtomicU32 = AtomicU32::new(0);
        let path = std::env::temp_dir().join(format!(
            "logsy-platform-settings-{}-{}",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::Relaxed)
        ));
        must(fs::create_dir(&path));
        Self(path)
    }

    pub fn settings(&self) -> PathBuf {
        self.0.join("settings.toml")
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

/// Denies everyone reading `path` until dropped. The file can still be
/// replaced.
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

/// The well-known SID of the Everyone group.
const EVERYONE: &str = "*S-1-1-0";

fn icacls(path: &Path, args: &[&str]) {
    let status = must(Command::new("icacls").arg(path).args(args).status());
    assert!(status.success(), "icacls {args:?} failed: {status}");
}

/// Settings with every preference set, derived from `seed`.
pub fn every_preference(seed: u64) -> Settings {
    let positive = NonZeroU64::new(seed);
    Settings {
        max_folder_files: positive,
        result_cap: positive,
        reorder_window_ms: Some(0),
        max_bookmarks: positive,
        log_font: Some(format!("Font {seed}")),
        log_font_size: positive,
        line_gap: Some(seed),
        wrap_lines: Some(seed.is_multiple_of(2)),
    }
}

/// Loads a file that must be unusable: the defaults apply, and the reason is
/// returned.
pub fn unusable(path: &Path) -> SettingsError {
    let loaded = load_settings(path);
    assert_eq!(loaded.settings, Settings::default());
    match loaded.origin {
        SettingsOrigin::Unusable(error) => error,
        other => panic!("expected an unusable file, got {other:?}"),
    }
}
