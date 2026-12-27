//! Shared helpers: a file opened and indexed, wholly or in part.

use std::fmt::Display;
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};

use logsy_app::{IndexedSource, LinePosition, LineTarget, OffsetTarget, go_to_line, go_to_offset};
use logsy_index::{CheckpointInterval, FollowedIndex, LineScanner};
use logsy_io::{
    EncodingChoice, PositionedReader, ReadLimits, ResolvedEncoding, detect_source_encoding,
};
use logsy_model::{ByteOffset, FileGeneration, SourceId};

pub const SOURCE: SourceId = SourceId::from_raw(7);
pub const GENERATION: FileGeneration = FileGeneration::from_raw(3);

pub fn must<T, E: Display>(result: Result<T, E>) -> T {
    result.unwrap_or_else(|error| panic!("{error}"))
}

/// A temporary folder with one log, removed when dropped.
pub struct Opened {
    folder: PathBuf,
    pub path: PathBuf,
    pub reader: PositionedReader,
    pub encoding: ResolvedEncoding,
    pub index: FollowedIndex,
}

impl Drop for Opened {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.folder);
    }
}

impl Opened {
    /// The whole of `bytes` indexed, with a checkpoint every 2 lines.
    pub fn new(bytes: &[u8]) -> Self {
        Self::indexed(bytes, bytes.len())
    }

    /// Only the first `indexed` bytes of `bytes` indexed.
    pub fn indexed(bytes: &[u8], indexed: usize) -> Self {
        static COUNTER: AtomicU32 = AtomicU32::new(0);
        let folder = std::env::temp_dir().join(format!(
            "logsy-app-navigation-{}-{}",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::Relaxed)
        ));
        must(fs::create_dir(&folder));
        let path = folder.join("app.log");
        must(fs::write(&path, bytes));
        let reader = must(PositionedReader::open(&path, ReadLimits::default()));
        let encoding = must(detect_source_encoding(&reader, EncodingChoice::Detect));
        let interval = must(CheckpointInterval::new(2));
        let mut index = FollowedIndex::new(GENERATION, interval, encoding);
        must(index.append(GENERATION, &bytes[..indexed]));
        Self {
            folder,
            path,
            reader,
            encoding,
            index,
        }
    }

    pub fn source(&self) -> IndexedSource<'_> {
        IndexedSource {
            source: SOURCE,
            generation: GENERATION,
            index: &self.index,
            reader: &self.reader,
        }
    }

    pub fn line(&self, line: u64) -> LineTarget {
        must(go_to_line(&self.source(), &mut scanner(), line))
    }

    pub fn offset(&self, offset: u64) -> OffsetTarget {
        let offset = ByteOffset::new(offset);
        must(go_to_offset(&self.source(), &mut scanner(), offset))
    }

    /// The position of a line that must exist.
    pub fn at(&self, line: u64) -> LinePosition {
        match self.line(line) {
            LineTarget::At(position) => position,
            other => panic!("line {line}: {other:?}"),
        }
    }
}

/// Reads three bytes at a time (two in UTF-16), so every case crosses reads.
pub fn scanner() -> LineScanner {
    must(LineScanner::new(3))
}

pub fn position(line: u64, offset: u64) -> LinePosition {
    LinePosition {
        source: SOURCE,
        generation: GENERATION,
        line,
        offset: ByteOffset::new(offset),
    }
}

/// `text` in UTF-16 LE with a byte order mark.
pub fn utf16(text: &str) -> Vec<u8> {
    let mut bytes = b"\xFF\xFE".to_vec();
    bytes.extend(text.encode_utf16().flat_map(u16::to_le_bytes));
    bytes
}
