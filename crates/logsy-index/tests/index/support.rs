//! Shared helpers: temporary files, fixtures, a reference line splitter and
//! index construction.

use std::fmt::Display;
use std::fs;
use std::ops::ControlFlow;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

use log_gen::{Encoding, GeneratorConfig, LineEnding, write_file};
use logsy_index::{CheckpointInterval, LineIndex, LineScanner, build_index};
use logsy_io::{
    EncodingChoice, PositionedReader, ReadLimits, ResolvedEncoding, detect_source_encoding,
    resolve_encoding,
};
use logsy_model::{ByteOffset, ByteSpan};

/// Chunk length used by tests that do not vary it.
pub const CHUNK: usize = 4096;

/// Unwraps a setup step, naming it in the panic. Helpers are not `#[test]`
/// functions, so Clippy's test exemption for `unwrap` does not cover them.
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
            "logsy-index-test-{}-{name}-{unique}",
            std::process::id()
        ));
        if path.exists() {
            must(fs::remove_dir_all(&path), "clear temp dir");
        }
        must(fs::create_dir_all(&path), "create temp dir");
        Self { path }
    }

    pub fn file(&self, name: &str, contents: &[u8]) -> PathBuf {
        let path = self.path.join(name);
        must(fs::write(&path, contents), "write file");
        path
    }

    pub fn generated(
        &self,
        line_ending: LineEnding,
        target_bytes: u64,
        partial: bool,
    ) -> (PathBuf, Vec<u8>, u64) {
        self.generated_in(Encoding::Utf8, line_ending, target_bytes, partial)
    }

    pub fn generated_in(
        &self,
        encoding: Encoding,
        line_ending: LineEnding,
        target_bytes: u64,
        partial: bool,
    ) -> (PathBuf, Vec<u8>, u64) {
        let path = self.path.join("generated.log");
        let config = GeneratorConfig {
            target_bytes,
            encoding,
            seed: 7,
            line_ending,
            partial_final_record: partial,
            long_line_per_mille: 5,
            long_line_bytes: 9_000,
            ..GeneratorConfig::default()
        };
        let summary = must(write_file(&config, &path), "generate");
        let bytes = must(fs::read(&path), "read fixture");
        (path, bytes, summary.physical_lines)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

pub fn reader(path: &Path) -> PositionedReader {
    must(
        PositionedReader::open(path, ReadLimits::default()),
        "open reader",
    )
}

pub fn interval(lines: u64) -> CheckpointInterval {
    must(CheckpointInterval::new(lines), "interval")
}

/// UTF-8 without a byte order mark: content starts at offset 0.
pub fn utf8() -> ResolvedEncoding {
    resolve_encoding(EncodingChoice::Detect, b"")
}

/// The encoding detected from the source's byte order mark.
pub fn detected(reader: &PositionedReader) -> ResolvedEncoding {
    must(
        detect_source_encoding(reader, EncodingChoice::Detect),
        "detect encoding",
    )
}

/// Indexes the whole source, in the encoding its byte order mark gives.
pub fn index_all(reader: &PositionedReader, interval: CheckpointInterval) -> LineIndex {
    let mut index = LineIndex::new(interval, detected(reader));
    must(
        build_index(reader, &mut index, CHUNK, |_| ControlFlow::Continue(())),
        "build",
    );
    index
}

pub fn scanner() -> LineScanner {
    must(LineScanner::new(CHUNK), "scanner")
}

pub fn span(start: u64, end: u64) -> ByteSpan {
    must(
        ByteSpan::new(ByteOffset::new(start), ByteOffset::new(end)),
        "span",
    )
}

/// Reference: the content span (terminator excluded) of every physical line,
/// by a plain split on LF with a CR before the LF dropped.
pub fn reference_lines(bytes: &[u8]) -> Vec<ByteSpan> {
    let mut lines = Vec::new();
    let mut start = 0_usize;
    for (position, byte) in bytes.iter().enumerate() {
        if *byte == b'\n' {
            let end = if position > start && bytes[position - 1] == b'\r' {
                position - 1
            } else {
                position
            };
            lines.push(span(start as u64, end as u64));
            start = position + 1;
        }
    }
    if start < bytes.len() {
        lines.push(span(start as u64, bytes.len() as u64));
    }
    lines
}
