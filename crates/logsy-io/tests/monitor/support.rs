//! Shared helpers: a temporary folder, a writer and configurations.

use std::fmt::Display;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use logsy_io::PollConfig;

/// Unwraps a setup step, naming it in the panic. Helpers are not `#[test]`
/// functions, so Clippy's test exemption for `unwrap` does not cover them.
pub fn must<T, E: Display>(result: Result<T, E>, step: &str) -> T {
    result.unwrap_or_else(|error| panic!("{step}: {error}"))
}

/// A fresh folder under the system temp directory, removed when dropped.
pub struct TempDir(PathBuf);

impl TempDir {
    pub fn new(name: &str) -> Self {
        static COUNTER: AtomicU32 = AtomicU32::new(0);
        let unique = COUNTER.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "logsy-io-monitor-{}-{name}-{unique}",
            std::process::id()
        ));
        must(fs::create_dir_all(&path), "create temp dir");
        Self(path)
    }

    pub fn file(&self, name: &str, bytes: &[u8]) -> PathBuf {
        let path = self.0.join(name);
        must(fs::write(&path, bytes), "write");
        path
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

pub fn append(path: &Path, bytes: &[u8]) {
    let mut file = must(
        OpenOptions::new().append(true).open(path),
        "open for append",
    );
    must(file.write_all(bytes), "append");
}

pub fn ms(value: u64) -> Duration {
    Duration::from_millis(value)
}

/// Polls every 100 ms, backing off to 800 ms, at most `max_polls` reads
/// per reconcile.
pub fn config(max_polls: u32) -> PollConfig {
    must(PollConfig::new(ms(100), ms(800), max_polls), "poll config")
}
