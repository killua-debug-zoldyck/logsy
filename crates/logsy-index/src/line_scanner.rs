use std::ops::ControlFlow;

use logsy_io::{PositionedReader, ResolvedEncoding};
use logsy_model::{ByteOffset, CancellationToken};

use crate::IndexError;
use crate::line_terminators::{LineTerminators, MAX_UNIT_LEN};

/// Result of looking for a line boundary near a byte offset.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BoundarySearch {
    /// The boundary is at this offset.
    Found(ByteOffset),
    /// The source ends first: the line runs to the end of the source.
    EndOfSource,
    /// No boundary within the scan limit, for example inside a giant line.
    BeyondScanLimit,
}

/// Finds line terminators by reading a source in bounded chunks through one
/// reusable buffer, so memory never depends on line length or file size.
///
/// Its public methods locate line boundaries around any byte offset without an
/// index, which is how a view scrolls by byte offset before indexing reaches
/// that offset. Each takes a scan limit, so a giant line costs at most that
/// many bytes of reading, and the source's resolved encoding, so that UTF-16
/// terminators are found as whole code units. Chunks are whole code units,
/// so a unit is never split between two reads.
///
/// A line may be gigabytes long, so a scan can take a while:
/// [`cancelled_by`](Self::cancelled_by) makes it stop at its next read.
#[derive(Debug)]
pub struct LineScanner {
    buf: Vec<u8>,
    cancel: CancellationToken,
}

impl LineScanner {
    /// A scanner that reads `chunk_len` bytes at a time, rounded down to whole
    /// code units of the source; a buffer shorter than one UTF-16 code unit
    /// is widened to one unit (two bytes). The length must not exceed the
    /// reader's read limit.
    ///
    /// # Errors
    ///
    /// Returns [`IndexError::InvalidChunkLen`] if `chunk_len` is zero.
    pub fn new(chunk_len: usize) -> Result<Self, IndexError> {
        if chunk_len == 0 {
            return Err(IndexError::InvalidChunkLen {
                requested: chunk_len,
            });
        }
        Ok(Self {
            buf: vec![0; chunk_len.max(MAX_UNIT_LEN)],
            cancel: CancellationToken::new(),
        })
    }

    /// Makes every scan check `cancel` before each read and stop with
    /// [`IndexError::Cancelled`] once it is cancelled.
    pub fn cancelled_by(mut self, cancel: CancellationToken) -> Self {
        self.cancel = cancel;
        self
    }

    /// The start of the line containing `offset`: the offset after the last LF
    /// before `offset`, or the content start (after any byte order mark) of
    /// `encoding`. An offset on a CR or LF, or inside the byte order mark,
    /// belongs to the line that terminator ends, or to the first line. Looks
    /// back at most `max_scan` bytes. An offset past the end of the source is
    /// treated as the end.
    ///
    /// # Errors
    ///
    /// Returns [`IndexError::Read`] if reading fails and
    /// [`IndexError::SourceChanged`] if the source shrinks during the scan.
    pub fn line_start_containing(
        &mut self,
        reader: &PositionedReader,
        encoding: ResolvedEncoding,
        offset: ByteOffset,
        max_scan: u64,
    ) -> Result<BoundarySearch, IndexError> {
        let terminators = LineTerminators::new(encoding);
        let step = terminators.whole_units(self.buf.len()) as u64;
        let mut end = offset.get().min(reader.current_len()?);
        // Code-unit boundaries, never before the content start.
        let floor = terminators.align_up(end.saturating_sub(max_scan));
        while end > floor {
            // Below `end`: `step` is at least one unit, so rounding up to a
            // boundary moves less than `step`.
            let start = terminators.align_up(end.saturating_sub(step).max(floor));
            let chunk = self.read_exact(reader, start, end)?;
            if let Some(terminator) = terminators.last_lf(start, chunk) {
                return Ok(BoundarySearch::Found(ByteOffset::new(
                    terminator + terminators.unit_len(),
                )));
            }
            end = start;
        }
        Ok(if end <= terminators.content_start() {
            BoundarySearch::Found(ByteOffset::new(terminators.content_start()))
        } else {
            BoundarySearch::BeyondScanLimit
        })
    }

    /// The start of the line after the one containing `offset`: the offset
    /// after the first LF that ends at or after `offset`, in `encoding`.
    /// Looks ahead at most `max_scan` bytes.
    ///
    /// # Errors
    ///
    /// Returns [`IndexError::Read`] if reading fails and
    /// [`IndexError::SourceChanged`] if the source shrinks during the scan.
    pub fn next_line_start(
        &mut self,
        reader: &PositionedReader,
        encoding: ResolvedEncoding,
        offset: ByteOffset,
        max_scan: u64,
    ) -> Result<BoundarySearch, IndexError> {
        let terminators = LineTerminators::new(encoding);
        let len = reader.current_len()?;
        let limit = offset.get().saturating_add(max_scan).min(len);
        // From the start of the unit containing `offset`, so that an offset
        // inside a UTF-16 LF still finds that LF.
        let from = terminators.align_down(offset.get());
        if let Some(terminator) = self.nth_terminator(reader, &terminators, from, 1, limit)? {
            return Ok(BoundarySearch::Found(ByteOffset::new(
                terminator + terminators.unit_len(),
            )));
        }
        Ok(if limit == len {
            BoundarySearch::EndOfSource
        } else {
            BoundarySearch::BeyondScanLimit
        })
    }

    /// The offset of the `n`-th LF (1-based) lying wholly in `[from, until)`.
    /// `from` must be a code-unit boundary.
    pub(crate) fn nth_terminator(
        &mut self,
        reader: &PositionedReader,
        terminators: &LineTerminators,
        from: u64,
        n: u64,
        until: u64,
    ) -> Result<Option<u64>, IndexError> {
        let mut remaining = n;
        self.scan_forward(reader, terminators, from, until, |start, chunk| {
            terminators.for_each_lf(start, chunk, |terminator| {
                remaining -= 1;
                if remaining == 0 {
                    ControlFlow::Break(terminator)
                } else {
                    ControlFlow::Continue(())
                }
            })
        })
    }

    /// The number of LFs lying wholly in `[from, until)`. `from` must be a
    /// code-unit boundary.
    pub(crate) fn count_terminators(
        &mut self,
        reader: &PositionedReader,
        terminators: &LineTerminators,
        from: u64,
        until: u64,
    ) -> Result<u64, IndexError> {
        let mut count = 0_u64;
        self.scan_forward(reader, terminators, from, until, |start, chunk| {
            terminators.for_each_lf(start, chunk, |_| {
                count += 1;
                ControlFlow::<()>::Continue(())
            })
        })?;
        Ok(count)
    }

    /// Whether the code unit at `offset` is CR.
    pub(crate) fn is_cr_at(
        &mut self,
        reader: &PositionedReader,
        terminators: &LineTerminators,
        offset: u64,
    ) -> Result<bool, IndexError> {
        let unit = self.read_exact(
            reader,
            offset,
            offset.saturating_add(terminators.unit_len()),
        )?;
        Ok(terminators.is_cr(unit))
    }

    /// Calls `visit` with each chunk of `[from, until)` in order, with the
    /// chunk's start offset, until it breaks. Every chunk but the last ends
    /// on a code-unit boundary when `from` is one.
    fn scan_forward<T>(
        &mut self,
        reader: &PositionedReader,
        terminators: &LineTerminators,
        from: u64,
        until: u64,
        mut visit: impl FnMut(u64, &[u8]) -> ControlFlow<T>,
    ) -> Result<Option<T>, IndexError> {
        let step = terminators.whole_units(self.buf.len()) as u64;
        let mut start = from;
        while start < until {
            let end = start.saturating_add(step).min(until);
            let chunk = self.read_exact(reader, start, end)?;
            if let ControlFlow::Break(found) = visit(start, chunk) {
                return Ok(Some(found));
            }
            start = end;
        }
        Ok(None)
    }

    /// Reads `[start, end)`, at most one buffer long, unless the scan was
    /// cancelled; a short read means the source shrank.
    fn read_exact(
        &mut self,
        reader: &PositionedReader,
        start: u64,
        end: u64,
    ) -> Result<&[u8], IndexError> {
        if self.cancel.is_cancelled() {
            return Err(IndexError::Cancelled);
        }
        // `end - start` never exceeds the buffer length, so it fits in usize.
        let want = (end - start) as usize;
        let offset = ByteOffset::new(start);
        let read = reader.read_at(offset, &mut self.buf[..want])?;
        if read < want {
            return Err(IndexError::SourceChanged { offset });
        }
        Ok(&self.buf[..read])
    }
}
