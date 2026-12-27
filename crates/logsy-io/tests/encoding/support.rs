//! Shared helpers.

use std::fmt::Display;
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};

use logsy_io::{DecodedText, SourceEncoding, decode};
use logsy_model::{ByteOffset, ByteSpan};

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
            "logsy-io-encoding-test-{}-{name}-{unique}",
            std::process::id()
        ));
        if path.exists() {
            must(fs::remove_dir_all(&path), "clear temp dir");
        }
        must(fs::create_dir_all(&path), "create temp dir");
        Self { path }
    }

    pub fn path(&self) -> &std::path::Path {
        &self.path
    }

    pub fn file(&self, name: &str, contents: &[u8]) -> PathBuf {
        let path = self.path.join(name);
        must(fs::write(&path, contents), "write file");
        path
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

pub fn decode_at_zero(encoding: SourceEncoding, bytes: &[u8]) -> DecodedText {
    decode(encoding, bytes, ByteOffset::new(0))
}

pub fn span(start: u64, end: u64) -> ByteSpan {
    must(
        ByteSpan::new(ByteOffset::new(start), ByteOffset::new(end)),
        "span",
    )
}

pub fn utf16le(text: &str) -> Vec<u8> {
    text.encode_utf16().flat_map(u16::to_le_bytes).collect()
}

pub fn utf16be(text: &str) -> Vec<u8> {
    text.encode_utf16().flat_map(u16::to_be_bytes).collect()
}

/// The source span of each character of `decoded`, in order.
pub fn char_spans(decoded: &DecodedText) -> Vec<(char, ByteSpan)> {
    decoded
        .text()
        .char_indices()
        .map(|(start, character)| {
            let end = start + character.len_utf8();
            let source = decoded
                .map()
                .source_span(start..end)
                .unwrap_or_else(|| panic!("no source span for text {start}..{end}"));
            (character, source)
        })
        .collect()
}
