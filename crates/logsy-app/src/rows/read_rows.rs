use std::collections::VecDeque;

use logsy_index::{BoundarySearch, IndexError, LineIndex, LineLookup, LineScanner};
use logsy_io::{PositionedReader, ResolvedEncoding};
use logsy_model::{ByteOffset, CancellationToken};

use super::row_text::{RowBounds, find_end, read_row, unit_len};
use crate::{IndexedSource, JumpTo, Row, RowAnswer, RowEnd, RowRequest, RowTarget, RowTop};

/// Read at once to find the ends of ordinary lines.
const SHORT_CHUNK: usize = 4 * 1024;
/// Read at once to get through a very long line.
const LONG_CHUNK: usize = 256 * 1024;
/// Looking back for the start of a line: after so many bytes it is a very
/// long line.
const QUICK_LOOK_BACK: u64 = 1024 * 1024;
/// Finding a line number reads from the last checkpoint. Beyond so many bytes
/// the rows are shown first, without it.
const QUICK_NUMBER: u64 = 4 * 1024 * 1024;

/// Reads the rows that `request` asks for, and how many of them it reads
/// depends on the request and never on the size of the source.
///
/// Rows are found from their bytes, so it works where `source`'s index has not
/// been yet; then their line numbers are unknown, unless the rows could be
/// counted from a line whose number is known.
///
/// One very long line can take seconds to get past. What is known before that
/// goes to `on_part`: take it over like the answer. `Ok(None)` means that
/// `cancel` was cancelled, which is checked before every read. Memory is
/// bounded by the request's limits and 260 KiB. Run it as a task.
///
/// # Errors
///
/// Returns [`IndexError::StaleGeneration`] if the index is of another
/// generation than the request, [`IndexError::SourceChanged`] if the source
/// shrank meanwhile, and [`IndexError::Read`] if reading fails.
pub fn read_rows(
    source: &IndexedSource<'_>,
    request: &RowRequest,
    cancel: &CancellationToken,
    on_part: impl FnMut(RowAnswer),
) -> Result<Option<RowAnswer>, IndexError> {
    let index = source.index.index(request.generation)?;
    let count = request.window + 2 * request.overscan;
    let task = ReadTask {
        reader: source.reader,
        index,
        encoding: index.encoding(),
        source_len: source.reader.current_len()?,
        request,
        bounds: RowBounds {
            text_bytes: request.limits.text_bytes(),
            memory: request.limits.row_bytes(count),
            level_search: request.limits.level_search(),
        },
        short: LineScanner::new(SHORT_CHUNK.min(source.reader.limits().max_read_len()))?
            .cancelled_by(cancel.clone()),
        long: LineScanner::new(LONG_CHUNK.min(source.reader.limits().max_read_len()))?
            .cancelled_by(cancel.clone()),
        rows: VecDeque::new(),
        top: None,
        on_part,
    };
    match task.run() {
        Ok(answer) => Ok(Some(answer)),
        Err(IndexError::Cancelled) => Ok(None),
        Err(error) => Err(error),
    }
}

struct ReadTask<'a, P> {
    reader: &'a PositionedReader,
    index: &'a LineIndex,
    encoding: ResolvedEncoding,
    source_len: u64,
    request: &'a RowRequest,
    bounds: RowBounds,
    short: LineScanner,
    long: LineScanner,
    rows: VecDeque<Row>,
    /// Place of the window's first row in `rows`, for a jump.
    top: Option<usize>,
    on_part: P,
}

impl<P: FnMut(RowAnswer)> ReadTask<'_, P> {
    fn run(mut self) -> Result<RowAnswer, IndexError> {
        let RowRequest {
            window, overscan, ..
        } = *self.request;
        match self.request.target {
            RowTarget::From(from) => self.read_below(from, window + overscan)?,
            RowTarget::Before(before) => {
                self.read_above(before, window + overscan)?;
            }
            RowTarget::Jump(to) => {
                let mut top = self.resolve(to)?;
                self.top = Some(0);
                if top.line.is_none() {
                    top.line = self.line_number(top)?;
                }
                self.read_below(top, window + overscan)?;
                // The last page is full: no window ends below the last line.
                let missing = window.saturating_sub(self.rows.len());
                let found = self.read_above(top, missing + overscan)?;
                self.top = Some(found - missing.min(found));
            }
        }
        Ok(self.answer())
    }

    fn answer(&mut self) -> RowAnswer {
        let start = self.top.map(|_| self.content_start());
        let rows = self.rows.make_contiguous();
        let top = self.top.and_then(|top| rows.get(top)).map(|row| RowTop {
            offset: row.start,
            line: row.line,
        });
        RowAnswer {
            request: *self.request,
            // Without rows, as in an empty source, the window is at the start.
            top: top.or(start),
            rows: rows.to_vec(),
            source_len: self.source_len,
        }
    }

    fn content_start(&self) -> RowTop {
        RowTop {
            offset: self.encoding.content_start,
            line: Some(1),
        }
    }

    /// The row to jump to.
    fn resolve(&mut self, to: JumpTo) -> Result<RowTop, IndexError> {
        let unknown = |offset| RowTop { offset, line: None };
        let start = self.encoding.content_start;
        let last_byte = self.source_len.saturating_sub(1);
        match to {
            JumpTo::Start => Ok(self.content_start()),
            JumpTo::End => Ok(unknown(self.line_start(ByteOffset::new(last_byte))?)),
            JumpTo::Offset(offset) => {
                let offset = ByteOffset::new(offset.get().min(last_byte));
                Ok(unknown(self.line_start(offset)?))
            }
            JumpTo::Rows { from, delta } => {
                let mut at = from;
                for _ in 0..delta.unsigned_abs() {
                    let next = if delta < 0 {
                        if at.offset <= start {
                            break;
                        }
                        self.line_before(at.offset)?
                    } else {
                        match self.line_after(at.offset)? {
                            Some(next) => next,
                            None => break,
                        }
                    };
                    at = RowTop {
                        offset: next,
                        line: at
                            .line
                            .map(|line| line.saturating_add_signed(delta.signum())),
                    };
                }
                Ok(at)
            }
        }
    }

    /// Reads up to `count` rows from `from` on.
    fn read_below(&mut self, from: RowTop, count: usize) -> Result<(), IndexError> {
        let mut at = Some(from.offset);
        let mut line = from.line;
        while let Some(start) = at.filter(|start| start.get() < self.source_len) {
            if self.rows.len() == count {
                break;
            }
            let mut row = self.read(start)?;
            row.line = line;
            self.rows.push_back(row);
            if self.rows.back().map(Row::end) == Some(RowEnd::Unknown) {
                self.send_part();
                let end = find_end(self.reader, self.encoding, &mut self.long, start)?;
                if let Some(row) = self.rows.back_mut() {
                    row.end = end;
                }
            }
            at = self.rows.back().and_then(Row::next).map(ByteOffset::new);
            line = line.map(|line| line + 1);
        }
        Ok(())
    }

    /// Reads up to `count` rows before `before`, and returns how many there
    /// were.
    fn read_above(&mut self, before: RowTop, count: usize) -> Result<usize, IndexError> {
        let mut at = before;
        for found in 0..count {
            if at.offset <= self.encoding.content_start {
                return Ok(found);
            }
            let start = self.line_before(at.offset)?;
            let mut row = self.read(start)?;
            if row.end == RowEnd::Unknown {
                row.end = RowEnd::NextLine(at.offset);
            }
            row.line = at.line.map(|line| line - 1);
            at = RowTop {
                offset: start,
                line: row.line,
            };
            self.rows.push_front(row);
            self.top = self.top.map(|top| top + 1);
        }
        Ok(count)
    }

    fn read(&mut self, start: ByteOffset) -> Result<Row, IndexError> {
        read_row(
            self.reader,
            self.encoding,
            &mut self.short,
            start,
            self.bounds,
        )
    }

    /// The start of the line before the one that starts at `start`.
    fn line_before(&mut self, start: ByteOffset) -> Result<ByteOffset, IndexError> {
        let terminator = start.get().saturating_sub(unit_len(self.encoding));
        self.line_start(ByteOffset::new(terminator))
    }

    /// The start of the line that holds `offset`.
    fn line_start(&mut self, offset: ByteOffset) -> Result<ByteOffset, IndexError> {
        let (reader, encoding) = (self.reader, self.encoding);
        let quick = self
            .short
            .line_start_containing(reader, encoding, offset, QUICK_LOOK_BACK)?;
        if let BoundarySearch::Found(start) = quick {
            return Ok(start);
        }
        self.send_part();
        let found = self
            .long
            .line_start_containing(reader, encoding, offset, u64::MAX)?;
        Ok(match found {
            BoundarySearch::Found(start) => start,
            BoundarySearch::EndOfSource | BoundarySearch::BeyondScanLimit => encoding.content_start,
        })
    }

    /// The start of the line after the one that starts at `start`, if there
    /// is one.
    fn line_after(&mut self, start: ByteOffset) -> Result<Option<ByteOffset>, IndexError> {
        let (reader, encoding) = (self.reader, self.encoding);
        let mut found = self
            .short
            .next_line_start(reader, encoding, start, QUICK_LOOK_BACK)?;
        if found == BoundarySearch::BeyondScanLimit {
            found = self
                .long
                .next_line_start(reader, encoding, start, u64::MAX)?;
        }
        Ok(match found {
            BoundarySearch::Found(next) if next.get() < self.source_len => Some(next),
            _ => None,
        })
    }

    /// The number of the line that starts at `top`, if the index has been
    /// there.
    fn line_number(&mut self, top: RowTop) -> Result<Option<u64>, IndexError> {
        if top.offset == self.encoding.content_start {
            return Ok(Some(1));
        }
        if top.offset.get() >= self.index.indexed_bytes() {
            return Ok(None);
        }
        if self.index.bytes_since_checkpoint(top.offset) > QUICK_NUMBER {
            // Far from a checkpoint, behind a very long line: show the rows
            // first.
            self.read_below(top, self.request.window)?;
            self.send_part();
            self.rows.clear();
        }
        LineLookup::new(self.index, self.reader).line_number_at(&mut self.long, top.offset)
    }

    /// Hands out what is known before something that can take long.
    fn send_part(&mut self) {
        if !self.rows.is_empty() {
            let part = self.answer();
            (self.on_part)(part);
        }
    }
}
