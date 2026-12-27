use logsy_io::{PositionedReader, ResolvedEncoding};
use logsy_model::{ByteOffset, ByteSpan, CancellationToken};

use crate::IndexError;
use crate::line_terminators::{LineTerminators, MAX_UNIT_LEN};

/// One physical line yielded by [`LineStream::next_line`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StreamLine<'a> {
    /// The 1-based line number.
    pub number: u64,
    /// The line's content in the source, terminator excluded.
    pub span: ByteSpan,
    /// The content bytes: all of them, or only the first `max_line_len`
    /// bytes (whole code units) of a longer line.
    pub bytes: &'a [u8],
    /// Whether `bytes` is shorter than `span`: the line was longer than the
    /// stream's maximum line length.
    pub truncated: bool,
}

/// What [`LineStream::next_line`] produced.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NextLine<'a> {
    /// The next line.
    Line(StreamLine<'a>),
    /// Every line up to the stream's end has been yielded.
    End,
    /// The token was cancelled before the next read. Nothing was consumed:
    /// calling again with an uncancelled token resumes where this call
    /// started.
    Cancelled,
}

/// Reads every physical line of a source in order, from the first line to the
/// length the source had when the stream was created, with memory bounded by
/// the maximum line length plus one read chunk.
///
/// Line boundaries follow the same rules as [`LineIndex`](crate::LineIndex):
/// LF or CRLF in code units of the resolved encoding, the first line after any
/// byte order mark, and a final line without terminator counted. A line longer
/// than the maximum is yielded once, with its full span and only its first
/// bytes; the rest is skipped without being buffered. A chunk ending inside a
/// line or a code unit changes nothing.
///
/// The cancellation token is checked before every read, including while
/// skipping a giant line, so cancellation latency is one read chunk.
#[derive(Debug)]
pub struct LineStream<'a> {
    reader: &'a PositionedReader,
    terminators: LineTerminators,
    chunk_len: usize,
    /// Holds the current line from `buf_start`; at most the maximum line
    /// length, in whole code units.
    buf: Vec<u8>,
    buf_start: u64,
    filled: usize,
    /// Reused for skipping the rest of an overlong line.
    skip_buf: Vec<u8>,
    line_start: u64,
    /// Where the search for the next LF resumes: no LF starts in
    /// `line_start..scan_from`.
    scan_from: u64,
    end: u64,
    /// Lines that start at or after this offset are not yielded.
    limit: u64,
    /// Whether `line_start` is only where to look for the first line start
    /// (one code unit before the segment's first unit boundary).
    seeking: bool,
    next_number: u64,
}

impl<'a> LineStream<'a> {
    /// A stream over `reader`'s source in `encoding`, reading at most
    /// `chunk_len` bytes at a time and buffering at most `max_line_len` bytes
    /// of a line. Both are rounded down to whole code units, and up to one
    /// unit. `chunk_len` must not exceed the reader's read limit.
    ///
    /// # Errors
    ///
    /// Returns [`IndexError::InvalidChunkLen`] or
    /// [`IndexError::InvalidMaxLineLen`] for a zero length, and
    /// [`IndexError::Read`] if the source length cannot be read.
    pub fn new(
        reader: &'a PositionedReader,
        encoding: ResolvedEncoding,
        chunk_len: usize,
        max_line_len: usize,
    ) -> Result<Self, IndexError> {
        let first = ByteOffset::new(encoding.content_start.get());
        Self::starting_at(reader, encoding, chunk_len, max_line_len, first, 1)
    }

    /// Like [`new`](Self::new), but starting at `start`, which must be the
    /// start of line `first_number` (found, for example, by
    /// [`LineScanner`](crate::LineScanner) or a [`LineLookup`](crate::LineLookup)).
    /// A start before the content start is moved to it.
    ///
    /// # Errors
    ///
    /// As for [`new`](Self::new).
    pub fn starting_at(
        reader: &'a PositionedReader,
        encoding: ResolvedEncoding,
        chunk_len: usize,
        max_line_len: usize,
        start: ByteOffset,
        first_number: u64,
    ) -> Result<Self, IndexError> {
        let terminators = LineTerminators::new(encoding);
        let first = start.get().max(terminators.content_start());
        let end = reader.current_len()?;
        let mut stream = Self::with_limits(reader, terminators, chunk_len, max_line_len, end)?;
        stream.restart_at(first, false);
        stream.next_number = first_number;
        Ok(stream)
    }

    /// A stream of the lines that start in `segment` of a source that is
    /// `source_len` bytes long, numbered from 1, so that the segments of a
    /// source, read in turn, give each of its lines exactly once. Lengths
    /// are as for [`new`](Self::new).
    ///
    /// A line that starts in the segment is read whole (up to the maximum
    /// line length), even past the segment's end. If the segment begins
    /// inside a line, that line belongs to an earlier segment: the stream
    /// starts after the next LF, looking for it only within the segment, so
    /// a segment inside a line longer than itself yields no lines and reads
    /// at most its own bytes. Whether the segment begins on a line start is
    /// told by the one code unit before it. Nothing is read before the first
    /// call to [`next_line`](Self::next_line), which checks the token before
    /// every read of that search too.
    ///
    /// # Errors
    ///
    /// Returns [`IndexError::InvalidChunkLen`] or
    /// [`IndexError::InvalidMaxLineLen`] for a zero length.
    pub fn segment(
        reader: &'a PositionedReader,
        encoding: ResolvedEncoding,
        chunk_len: usize,
        max_line_len: usize,
        segment: ByteSpan,
        source_len: u64,
    ) -> Result<Self, IndexError> {
        let terminators = LineTerminators::new(encoding);
        let mut stream =
            Self::with_limits(reader, terminators, chunk_len, max_line_len, source_len)?;
        stream.limit = segment.end().get();
        let first = terminators.align_up(segment.start().get());
        if first == terminators.content_start() {
            stream.restart_at(first, false);
        } else {
            // A code-unit boundary after the content start, so at least one
            // unit after it.
            stream.restart_at(first - terminators.unit_len(), true);
        }
        Ok(stream)
    }

    /// A stream that has not started, reading up to `end`.
    fn with_limits(
        reader: &'a PositionedReader,
        terminators: LineTerminators,
        chunk_len: usize,
        max_line_len: usize,
        end: u64,
    ) -> Result<Self, IndexError> {
        if chunk_len == 0 {
            return Err(IndexError::InvalidChunkLen {
                requested: chunk_len,
            });
        }
        if max_line_len == 0 {
            return Err(IndexError::InvalidMaxLineLen {
                requested: max_line_len,
            });
        }
        Ok(Self {
            reader,
            terminators,
            chunk_len: terminators.whole_units(chunk_len),
            buf: vec![0; terminators.whole_units(max_line_len.max(MAX_UNIT_LEN))],
            buf_start: 0,
            filled: 0,
            skip_buf: Vec::new(),
            line_start: 0,
            scan_from: 0,
            end,
            limit: u64::MAX,
            seeking: false,
            next_number: 1,
        })
    }

    /// Empties the buffer and goes on from `offset`: a line start, or where
    /// to look for one if `seeking`.
    fn restart_at(&mut self, offset: u64, seeking: bool) {
        self.buf_start = offset;
        self.filled = 0;
        self.line_start = offset;
        self.scan_from = offset;
        self.seeking = seeking;
    }

    /// The source length when the stream was created: the stream ends there
    /// even if the source keeps growing.
    pub fn end(&self) -> u64 {
        self.end
    }

    /// The next line, [`NextLine::End`] after the last one, or
    /// [`NextLine::Cancelled`] if `cancel` is cancelled when a read is due.
    ///
    /// # Errors
    ///
    /// Returns [`IndexError::Read`] if reading fails and
    /// [`IndexError::SourceChanged`] if the source became shorter than it was
    /// when the stream was created.
    pub fn next_line(&mut self, cancel: &CancellationToken) -> Result<NextLine<'_>, IndexError> {
        if self.seeking && !self.seek_line_start(cancel)? {
            return Ok(NextLine::Cancelled);
        }
        loop {
            if self.line_start >= self.end.min(self.limit) {
                return Ok(NextLine::End);
            }
            let buf_end = self.buf_start + self.filled as u64;
            let from = (self.scan_from - self.buf_start) as usize;
            if let Some(terminator) = self.find_lf(self.scan_from, from) {
                return self.yield_line(terminator);
            }
            // A unit cut by the end of the buffer is searched again once its
            // second byte has been read.
            self.scan_from = self.scan_from.max(self.terminators.align_down(buf_end));
            if buf_end >= self.end {
                // The final line has no terminator.
                let start = self.line_start;
                let number = self.advance_to(self.end);
                let span = self.span_to(start, self.end)?;
                let from = (start - self.buf_start) as usize;
                return Ok(NextLine::Line(StreamLine {
                    number,
                    span,
                    bytes: &self.buf[from..self.filled],
                    truncated: false,
                }));
            }
            if cancel.is_cancelled() {
                return Ok(NextLine::Cancelled);
            }
            self.discard_before_line_start();
            if self.filled == self.buf.len() {
                return self.yield_overlong_line(cancel);
            }
            self.fill()?;
        }
    }

    /// Moves to the first line start after `line_start`, which is a code-unit
    /// boundary, and before the limit, or to the limit if there is none.
    /// Returns `false`, having moved nowhere, if `cancel` was cancelled
    /// before a read.
    fn seek_line_start(&mut self, cancel: &CancellationToken) -> Result<bool, IndexError> {
        let stop = self.end.min(self.limit);
        let mut position = self.line_start;
        let found = loop {
            if position >= stop {
                break self.limit;
            }
            if cancel.is_cancelled() {
                return Ok(false);
            }
            // Whole units, so `position` stays on a boundary until the last
            // read.
            let want = (stop - position).min(self.chunk_len.min(self.buf.len()) as u64) as usize;
            let chunk = read_exact(self.reader, position, &mut self.buf[..want])?;
            let terminator = self
                .terminators
                .for_each_lf(position, chunk, std::ops::ControlFlow::Break)
                .break_value();
            if let Some(terminator) = terminator {
                break terminator + self.terminators.unit_len();
            }
            position += want as u64;
        };
        self.restart_at(found, false);
        Ok(true)
    }

    /// The first LF unit wholly within `buf[from..filled]`, which starts at
    /// source offset `start`.
    fn find_lf(&self, start: u64, from: usize) -> Option<u64> {
        self.terminators
            .for_each_lf(
                start,
                &self.buf[from..self.filled],
                std::ops::ControlFlow::Break,
            )
            .break_value()
    }

    /// Yields the buffered line that the LF at `terminator` ends.
    fn yield_line(&mut self, terminator: u64) -> Result<NextLine<'_>, IndexError> {
        let unit_len = self.terminators.unit_len();
        let mut content_end = terminator;
        if terminator >= self.line_start + unit_len {
            let cr = (terminator - unit_len - self.buf_start) as usize;
            if self
                .terminators
                .is_cr(&self.buf[cr..cr + unit_len as usize])
            {
                content_end -= unit_len;
            }
        }
        let start = self.line_start;
        let number = self.advance_to(terminator + unit_len);
        let span = self.span_to(start, content_end)?;
        let range = (start - self.buf_start) as usize..(content_end - self.buf_start) as usize;
        Ok(NextLine::Line(StreamLine {
            number,
            span,
            bytes: &self.buf[range],
            truncated: false,
        }))
    }

    /// Yields a line that filled the whole buffer without an LF: skips to its
    /// terminator or the end of the source without buffering the rest. If
    /// `cancel` is cancelled during the skip, nothing is consumed and the next
    /// call starts the skip again.
    fn yield_overlong_line(
        &mut self,
        cancel: &CancellationToken,
    ) -> Result<NextLine<'_>, IndexError> {
        let unit_len = self.terminators.unit_len();
        let unit = unit_len as usize;
        let buf_end = self.buf_start + self.filled as u64;
        let mut previous_is_cr = self.terminators.is_cr(&self.buf[self.filled - unit..]);
        if self.skip_buf.is_empty() {
            self.skip_buf = vec![0; self.chunk_len];
        }
        let mut position = buf_end;
        let (content_end, next_start) = loop {
            if position >= self.end {
                break (self.end, self.end);
            }
            if cancel.is_cancelled() {
                return Ok(NextLine::Cancelled);
            }
            let want = (self.end - position).min(self.chunk_len as u64) as usize;
            let chunk = read_exact(self.reader, position, &mut self.skip_buf[..want])?;
            let found = self
                .terminators
                .for_each_lf(position, chunk, std::ops::ControlFlow::Break)
                .break_value();
            if let Some(terminator) = found {
                let cr_before = if terminator >= position + unit_len {
                    let cr = (terminator - unit_len - position) as usize;
                    self.terminators.is_cr(&chunk[cr..cr + unit])
                } else {
                    previous_is_cr
                };
                let content_end = if cr_before {
                    terminator - unit_len
                } else {
                    terminator
                };
                break (content_end, terminator + unit_len);
            }
            // Whole units only, except at the end of the source.
            previous_is_cr =
                chunk.len() >= unit && self.terminators.is_cr(&chunk[chunk.len() - unit..]);
            position += want as u64;
        };
        let start = self.buf_start;
        let number = self.advance_to(next_start);
        let span = self.span_to(start, content_end)?;
        let kept = self.filled.min((content_end - start) as usize);
        self.buf_start = next_start;
        self.filled = 0;
        Ok(NextLine::Line(StreamLine {
            number,
            span,
            bytes: &self.buf[..kept],
            truncated: (kept as u64) < span.len(),
        }))
    }

    /// Moves to the line starting at `next_start` and returns the number of
    /// the line just finished.
    fn advance_to(&mut self, next_start: u64) -> u64 {
        let number = self.next_number;
        self.next_number += 1;
        self.line_start = next_start;
        self.scan_from = next_start;
        number
    }

    fn span_to(&self, start: u64, end: u64) -> Result<ByteSpan, IndexError> {
        ByteSpan::new(ByteOffset::new(start), ByteOffset::new(end)).map_err(|_| {
            IndexError::SourceChanged {
                offset: ByteOffset::new(start),
            }
        })
    }

    /// Drops buffered bytes before the current line.
    fn discard_before_line_start(&mut self) {
        if self.line_start > self.buf_start {
            let consumed = (self.line_start - self.buf_start) as usize;
            self.buf.copy_within(consumed..self.filled, 0);
            self.filled -= consumed;
            self.buf_start = self.line_start;
        }
    }

    /// Reads the next chunk into the free end of the buffer.
    fn fill(&mut self) -> Result<(), IndexError> {
        let buf_end = self.buf_start + self.filled as u64;
        let free = self.buf.len() - self.filled;
        let want = (self.end - buf_end).min(free.min(self.chunk_len) as u64) as usize;
        let target = &mut self.buf[self.filled..self.filled + want];
        read_exact(self.reader, buf_end, target)?;
        self.filled += want;
        Ok(())
    }
}

/// Reads exactly `buf.len()` bytes at `offset`; fewer means the source
/// shrank.
fn read_exact<'b>(
    reader: &PositionedReader,
    offset: u64,
    buf: &'b mut [u8],
) -> Result<&'b [u8], IndexError> {
    let at = ByteOffset::new(offset);
    let read = reader.read_at(at, buf)?;
    if read < buf.len() {
        return Err(IndexError::SourceChanged { offset: at });
    }
    Ok(&buf[..read])
}
