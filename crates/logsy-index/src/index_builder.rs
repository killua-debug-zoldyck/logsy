use std::ops::ControlFlow;

use logsy_io::PositionedReader;
use logsy_model::ByteOffset;

use crate::{IndexError, LineIndex};

/// Progress of [`build_index`], reported after each chunk.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BuildProgress {
    /// Bytes indexed so far, from the start of the source.
    pub indexed_bytes: u64,
    /// The source length when this build started; the build stops there even
    /// if the source keeps growing.
    pub target_bytes: u64,
}

/// How [`build_index`] ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BuildOutcome {
    /// Every byte up to the target was indexed.
    Complete,
    /// The progress callback asked to stop. The index is valid for the bytes
    /// indexed so far; building again resumes from there.
    Stopped,
}

/// Extends `index` to the source's current length, reading `chunk_len` bytes
/// at a time.
///
/// After each chunk, `on_chunk` receives the progress and decides whether to
/// continue, which is how a task reports progress and honours cancellation
/// between chunks; the cancellation latency is the time to read and index one
/// chunk. Building again later indexes only bytes appended since.
///
/// # Errors
///
/// Returns [`IndexError::InvalidChunkLen`] for a zero `chunk_len`,
/// [`IndexError::Read`] if reading fails (including a `chunk_len` above the
/// reader's limit), and [`IndexError::SourceChanged`] if the source becomes
/// shorter than it was when the build started.
pub fn build_index(
    reader: &PositionedReader,
    index: &mut LineIndex,
    chunk_len: usize,
    mut on_chunk: impl FnMut(BuildProgress) -> ControlFlow<()>,
) -> Result<BuildOutcome, IndexError> {
    if chunk_len == 0 {
        return Err(IndexError::InvalidChunkLen {
            requested: chunk_len,
        });
    }
    let target_bytes = reader.current_len()?;
    let mut buf = vec![0_u8; chunk_len];
    while index.indexed_bytes() < target_bytes {
        let remaining = target_bytes - index.indexed_bytes();
        let want =
            usize::try_from(remaining).map_or(chunk_len, |remaining| remaining.min(chunk_len));
        let offset = ByteOffset::new(index.indexed_bytes());
        let read = reader.read_at(offset, &mut buf[..want])?;
        if read == 0 {
            return Err(IndexError::SourceChanged { offset });
        }
        index.append(&buf[..read])?;
        let progress = BuildProgress {
            indexed_bytes: index.indexed_bytes(),
            target_bytes,
        };
        if on_chunk(progress).is_break() {
            return Ok(BuildOutcome::Stopped);
        }
    }
    Ok(BuildOutcome::Complete)
}
