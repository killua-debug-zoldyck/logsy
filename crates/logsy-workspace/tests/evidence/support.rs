//! Shared helpers: temporary folders, sources and event references.

use std::fmt::Display;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::SystemTime;

use logsy_io::{PositionedReader, ReadLimits, ResolvedEncoding, SourceEncoding};
use logsy_model::{
    ByteOffset, ByteSpan, EventRef, FileGeneration, LineRange, Provenance, SourceId,
};

/// UTF-8 without a byte order mark; a raw export does not depend on it.
pub const UTF8: ResolvedEncoding = ResolvedEncoding {
    encoding: SourceEncoding::Utf8,
    content_start: ByteOffset::new(0),
    has_bom: false,
};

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
            "logsy-workspace-evidence-{}-{name}-{unique}",
            std::process::id()
        ));
        must(fs::create_dir_all(&path), "create temp dir");
        Self(path)
    }

    pub fn path(&self) -> &Path {
        &self.0
    }

    pub fn file(&self, name: &str, bytes: &[u8]) -> PathBuf {
        let path = self.0.join(name);
        if let Some(parent) = path.parent() {
            must(fs::create_dir_all(parent), "create parent");
        }
        must(fs::write(&path, bytes), "write");
        path
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

pub fn open(path: &Path, limits: ReadLimits) -> PositionedReader {
    must(PositionedReader::open(path, limits), "open source")
}

/// The event of `source`, generation `generation`, spanning `start..end`
/// on `count` lines from line `first`.
pub fn event(
    source: u64,
    generation: u32,
    (start, end): (u64, u64),
    (first, count): (u64, u64),
) -> EventRef {
    EventRef::new(
        Provenance::new(
            SourceId::from_raw(source),
            FileGeneration::from_raw(generation),
            must(
                ByteSpan::new(ByteOffset::new(start), ByteOffset::new(end)),
                "span",
            ),
        ),
        must(LineRange::new(first, count), "lines"),
    )
}

/// A file's bytes and last-write time, to show it did not change.
pub fn fingerprint(path: &Path) -> (Vec<u8>, SystemTime, u64) {
    let metadata = must(fs::metadata(path), "metadata");
    (
        must(fs::read(path), "read"),
        must(metadata.modified(), "modified"),
        metadata.len(),
    )
}

/// The text of the manifest in `dir`.
pub fn manifest(dir: &Path) -> String {
    must(
        fs::read_to_string(dir.join("manifest.jsonl")),
        "read manifest",
    )
}

/// The JSON string literal of `path`, as the manifest writes it.
pub fn json_path(path: &Path) -> String {
    format!("\"{}\"", path.display().to_string().replace('\\', "\\\\"))
}
