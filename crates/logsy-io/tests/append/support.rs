//! Shared helpers: a temporary log with a writer that appends to it, and
//! polling an append reader until it has nothing new.

use std::fmt::Display;
use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};

use logsy_io::{AppendReader, Appended, PositionedReader, ReadLimits};
use logsy_model::ByteSpan;

/// Unwraps a setup step, naming it in the panic. Helpers are not `#[test]`
/// functions, so Clippy's test exemption for `unwrap` does not cover them.
pub fn must<T, E: Display>(result: Result<T, E>, step: &str) -> T {
    result.unwrap_or_else(|error| panic!("{step}: {error}"))
}

/// A log file in its own temporary directory, removed when dropped, with a
/// writer that appends to it while it is read.
pub struct GrowingLog {
    dir: PathBuf,
    pub path: PathBuf,
    writer: File,
}

impl GrowingLog {
    pub fn new(name: &str, initial: &[u8]) -> Self {
        static COUNTER: AtomicU32 = AtomicU32::new(0);
        let unique = COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "logsy-io-append-{}-{name}-{unique}",
            std::process::id()
        ));
        must(fs::create_dir_all(&dir), "create temp dir");
        let path = dir.join("growing.log");
        must(fs::write(&path, initial), "write initial bytes");
        let writer = must(OpenOptions::new().append(true).open(&path), "open writer");
        Self { dir, path, writer }
    }

    pub fn append(&mut self, bytes: &[u8]) {
        must(self.writer.write_all(bytes), "append");
        must(self.writer.flush(), "flush");
    }

    pub fn reader(&self) -> PositionedReader {
        must(
            PositionedReader::open(&self.path, ReadLimits::default()),
            "open reader",
        )
    }
}

impl Drop for GrowingLog {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

/// Polls until nothing new is available, returning every delivered span and
/// its bytes, and the bytes held back at the end.
pub fn drain(
    append: &mut AppendReader,
    reader: &PositionedReader,
) -> (Vec<(ByteSpan, Vec<u8>)>, u64) {
    let mut delivered = Vec::new();
    loop {
        match must(append.poll(reader), "poll") {
            Appended::Bytes { span, bytes, .. } => delivered.push((span, bytes.to_vec())),
            Appended::Nothing { held_back } => return (delivered, held_back),
            Appended::Shrunk { .. } => panic!("the source did not shrink"),
        }
    }
}

/// `bytes` with a UTF-16 LE byte order mark, encoded from `text`.
pub fn utf16_le(text: &str) -> Vec<u8> {
    text.encode_utf16().flat_map(u16::to_le_bytes).collect()
}

/// `text` encoded as UTF-16 BE.
pub fn utf16_be(text: &str) -> Vec<u8> {
    text.encode_utf16().flat_map(u16::to_be_bytes).collect()
}
