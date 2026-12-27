//! Shared helpers: temporary directories and `log-gen` fixtures.

use std::fmt::Display;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

use log_gen::{GeneratorConfig, write_file};
use logsy_io::{PositionedReader, ReadLimits};

/// Unwraps a setup step, naming it in the panic. Test helpers are not
/// `#[test]` functions, so Clippy's test exemption for `unwrap` does not
/// cover them.
pub fn must<T, E: Display>(result: Result<T, E>, step: &str) -> T {
    result.unwrap_or_else(|error| panic!("{step}: {error}"))
}

/// A fresh directory under the system temp directory, removed when dropped.
pub struct TempDir {
    path: PathBuf,
}

impl TempDir {
    pub fn new(name: &str) -> Self {
        static COUNTER: AtomicU32 = AtomicU32::new(0);
        let unique = COUNTER.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "logsy-io-test-{}-{name}-{unique}",
            std::process::id()
        ));
        if path.exists() {
            must(fs::remove_dir_all(&path), "clear temp dir");
        }
        must(fs::create_dir_all(&path), "create temp dir");
        Self { path }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Writes `contents` to `name` inside the directory.
    pub fn file(&self, name: &str, contents: &[u8]) -> PathBuf {
        let path = self.path.join(name);
        must(fs::write(&path, contents), "write fixture");
        path
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

/// A `log-gen` file of about `target_bytes`, with every kind of record
/// enabled, and the bytes it contains as read independently by `std`.
pub fn generated_fixture(dir: &TempDir, target_bytes: u64) -> (PathBuf, Vec<u8>) {
    let path = dir.path().join("generated.log");
    let config = GeneratorConfig {
        target_bytes,
        seed: 42,
        long_line_per_mille: 5,
        long_line_bytes: 10_000,
        ..GeneratorConfig::default()
    };
    must(write_file(&config, &path), "generate fixture");
    let bytes = must(fs::read(&path), "read fixture");
    (path, bytes)
}

pub fn open(path: &Path) -> PositionedReader {
    must(
        PositionedReader::open(path, ReadLimits::default()),
        "open reader",
    )
}
