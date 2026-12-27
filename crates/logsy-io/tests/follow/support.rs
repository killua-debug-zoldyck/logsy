//! Shared helpers: a temporary folder, a writer and collected follow events.

use std::fmt::Display;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

use logsy_io::{EncodingChoice, FollowEvent, FollowedSource, ReadLimits, ResetReason};
use logsy_model::FileGeneration;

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
            "logsy-io-follow-{}-{name}-{unique}",
            std::process::id()
        ));
        must(fs::create_dir_all(&path), "create temp dir");
        Self(path)
    }

    pub fn path(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

pub fn write(path: &Path, bytes: &[u8]) {
    must(fs::write(path, bytes), "write");
}

pub fn append(path: &Path, bytes: &[u8]) {
    let mut file = must(
        OpenOptions::new().append(true).open(path),
        "open for append",
    );
    must(file.write_all(bytes), "append");
}

/// Empties the file in place and writes `bytes`, as copy-truncate rotation
/// does.
pub fn truncate_and_write(path: &Path, bytes: &[u8]) {
    let mut file = must(
        OpenOptions::new().write(true).open(path),
        "open for truncate",
    );
    must(file.set_len(0), "truncate");
    must(file.write_all(bytes), "rewrite");
}

pub fn follow(path: &Path) -> FollowedSource {
    must(
        FollowedSource::open(path, EncodingChoice::Detect, ReadLimits::default()),
        "follow",
    )
}

/// A follow event without borrowed bytes.
#[derive(Debug, PartialEq, Eq)]
pub enum Seen {
    Bytes(u32, Vec<u8>),
    Reset(u32, ResetReason),
    Missing,
}

/// Polls until the source is idle, collecting what was seen.
pub fn poll_until_idle(source: &mut FollowedSource) -> Vec<Seen> {
    let mut seen = Vec::new();
    for _ in 0..1000 {
        match must(source.poll(), "poll") {
            FollowEvent::Appended {
                generation, bytes, ..
            } => seen.push(Seen::Bytes(generation.get(), bytes.to_vec())),
            FollowEvent::Reset {
                generation, reason, ..
            } => seen.push(Seen::Reset(generation.get(), reason)),
            FollowEvent::Missing => {
                seen.push(Seen::Missing);
                return seen;
            }
            FollowEvent::Idle { .. } => return seen,
        }
    }
    panic!("source never became idle: {seen:?}");
}

pub fn generation(raw: u32) -> FileGeneration {
    FileGeneration::from_raw(raw)
}
