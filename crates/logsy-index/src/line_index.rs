use std::convert::Infallible;
use std::ops::ControlFlow;

use logsy_io::ResolvedEncoding;
use logsy_model::ByteOffset;

use crate::checkpoint_list::CheckpointList;
use crate::line_terminators::LineTerminators;
use crate::{CheckpointInterval, IndexError};

/// A sparse map from line numbers to byte offsets for the first
/// [`indexed_bytes`](Self::indexed_bytes) bytes of one file generation.
///
/// Checkpoint `k` is the start offset of line `k × N + 1` (1-based), where N
/// is the interval; checkpoint 0 is the content start, after any byte order
/// mark. Memory is `8 × lines / N` bytes, whatever the line lengths. Bytes
/// are added with [`append`](Self::append) in source order; how they are split
/// into chunks does not affect the result, even when a chunk ends inside a
/// UTF-16 code unit.
///
/// Terminators are code units of the source's encoding: in UTF-16, LF is the
/// unit 0x000A at a code-unit boundary, never the byte 0x0A alone.
///
/// A clone is a snapshot that shares almost all of the checkpoints: it copies at
/// most 8 KiB of them, and a pointer for each million lines at the default
/// interval. So a growing index can be copied under a lock and used without it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LineIndex {
    interval: CheckpointInterval,
    line_terminators: LineTerminators,
    checkpoints: CheckpointList,
    indexed_bytes: u64,
    /// Line terminators (LF) seen. At most `indexed_bytes`, so it cannot
    /// overflow while `indexed_bytes` does not.
    terminators: u64,
    /// Offset just after the last LF seen, or the content start.
    last_line_start: u64,
    /// Where the last line that has its LF starts, if there is one.
    completed_line_start: u64,
    /// The first byte of a code unit that the last chunk ended inside.
    partial_unit: Option<u8>,
}

/// A known line start: `offset` is where 1-based line `line` begins.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Checkpoint {
    pub(crate) line: u64,
    pub(crate) offset: ByteOffset,
}

impl LineIndex {
    /// An empty index for a source in `encoding`, as resolved by
    /// `logsy_io::detect_source_encoding` or `logsy_io::resolve_encoding`.
    /// The first line starts at the encoding's content start, so a byte order
    /// mark belongs to no line.
    pub fn new(interval: CheckpointInterval, encoding: ResolvedEncoding) -> Self {
        let line_terminators = LineTerminators::new(encoding);
        let content_start = line_terminators.content_start();
        Self {
            interval,
            line_terminators,
            checkpoints: CheckpointList::new(content_start),
            indexed_bytes: 0,
            terminators: 0,
            last_line_start: content_start,
            completed_line_start: content_start,
            partial_unit: None,
        }
    }

    /// Counts the byte order mark as indexed, for a reader that skips it: the
    /// next bytes to [`append`](Self::append) are those at the content start.
    /// Does nothing once anything is indexed.
    pub(crate) fn skip_byte_order_mark(&mut self) {
        if self.indexed_bytes == 0 {
            self.indexed_bytes = self.line_terminators.content_start();
        }
    }

    /// The interval this index was built with.
    pub fn interval(&self) -> CheckpointInterval {
        self.interval
    }

    /// The encoding this index was built for. Pass it to [`LineScanner`]
    /// methods so scans find the same line boundaries as the index.
    ///
    /// [`LineScanner`]: crate::LineScanner
    pub fn encoding(&self) -> ResolvedEncoding {
        self.line_terminators.encoding()
    }

    pub(crate) fn line_terminators(&self) -> &LineTerminators {
        &self.line_terminators
    }

    /// Indexes `chunk`, the bytes that follow those already indexed.
    ///
    /// # Errors
    ///
    /// Returns [`IndexError::OffsetOverflow`] if the total would exceed
    /// `u64::MAX` bytes; the index is unchanged.
    pub fn append(&mut self, chunk: &[u8]) -> Result<(), IndexError> {
        let base = self.indexed_bytes;
        let end = base
            .checked_add(chunk.len() as u64)
            .ok_or(IndexError::OffsetOverflow)?;
        let Some(&first) = chunk.first() else {
            return Ok(());
        };
        let line_terminators = self.line_terminators;
        if let Some(previous) = self.partial_unit.take()
            && line_terminators.is_split_lf(previous, first)
        {
            // The unit began at `base - 1`, its second byte is at `base`.
            self.record_line_end(base + 1);
        }
        let unit_len = line_terminators.unit_len();
        let ControlFlow::Continue(()) = line_terminators.for_each_lf(base, chunk, |terminator| {
            // Cannot overflow: the whole unit lies within `..end`.
            self.record_line_end(terminator + unit_len);
            ControlFlow::<Infallible>::Continue(())
        });
        self.partial_unit = line_terminators.trailing_partial_unit(base, chunk);
        self.indexed_bytes = end;
        Ok(())
    }

    /// Records a terminator that ends just before `next_line_start`.
    fn record_line_end(&mut self, next_line_start: u64) {
        self.terminators += 1;
        self.completed_line_start = self.last_line_start;
        self.last_line_start = next_line_start;
        if self.terminators.is_multiple_of(self.interval.get()) {
            self.checkpoints.push(next_line_start);
        }
    }

    /// How many bytes, from the start of the source, have been indexed.
    pub fn indexed_bytes(&self) -> u64 {
        self.indexed_bytes
    }

    /// Physical lines in the indexed bytes, counting a final line without a
    /// terminator. While the source is still being indexed, or still growing,
    /// that final line may continue in bytes not yet indexed.
    pub fn line_count(&self) -> u64 {
        self.terminators + u64::from(self.has_partial_line())
    }

    /// Whether the indexed bytes end in a line without a terminator: a
    /// partial record that a writer may still be completing (or a final line
    /// that simply has no terminator). It is counted by
    /// [`line_count`](Self::line_count), never dropped, and a view should
    /// mark it as possibly incomplete. A CR waiting for its LF, or half of a
    /// UTF-16 LF, leaves the line partial.
    pub fn has_partial_line(&self) -> bool {
        self.indexed_bytes > self.last_line_start
    }

    /// The number and start of the last indexed line, or `None` without
    /// lines. A line counts from its first byte; whether this one has its
    /// terminator is [`has_partial_line`](Self::has_partial_line). It reads
    /// nothing, so a view can follow a growing source with it.
    pub fn last_line(&self) -> Option<(u64, ByteOffset)> {
        let start = if self.has_partial_line() {
            self.last_line_start
        } else {
            self.completed_line_start
        };
        let line = self.line_count();
        (line > 0).then(|| (line, ByteOffset::new(start)))
    }

    /// Heap memory held by the index, in bytes.
    pub fn heap_bytes(&self) -> usize {
        self.checkpoints.heap_bytes()
    }

    /// How far `offset` is behind the last known line start before it: the
    /// most that finding its line number reads. It is large only behind very
    /// long lines, or beyond the indexed bytes.
    pub fn bytes_since_checkpoint(&self, offset: ByteOffset) -> u64 {
        let checkpoint = self.checkpoint_for_offset(offset).offset;
        offset.get().saturating_sub(checkpoint.get())
    }

    /// The last checkpoint at or before 1-based `line`, which must be between
    /// 1 and [`line_count`](Self::line_count).
    pub(crate) fn checkpoint_for_line(&self, line: u64) -> Checkpoint {
        let wanted = (line.saturating_sub(1) / self.interval.get()) as usize;
        // A line within `line_count` has its checkpoint recorded, so the clamp
        // never changes a valid query; it only keeps the lookup in bounds.
        let k = wanted.min(self.checkpoints.len() - 1);
        self.checkpoint(k)
    }

    /// The last checkpoint at or before `offset`; checkpoint 0 for an offset
    /// inside the byte order mark.
    pub(crate) fn checkpoint_for_offset(&self, offset: ByteOffset) -> Checkpoint {
        // Checkpoint 0 is offset 0, so at least one checkpoint qualifies.
        let after = self.checkpoints.count_up_to(offset.get());
        self.checkpoint(after.saturating_sub(1))
    }

    fn checkpoint(&self, k: usize) -> Checkpoint {
        Checkpoint {
            // Cannot overflow: `k × N` is at most the number of terminators.
            line: k as u64 * self.interval.get() + 1,
            offset: ByteOffset::new(
                self.checkpoints
                    .get(k)
                    .unwrap_or_else(|| self.line_terminators.content_start()),
            ),
        }
    }
}
