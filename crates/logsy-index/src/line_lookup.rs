use logsy_io::PositionedReader;
use logsy_model::{ByteOffset, ByteSpan};

use crate::{IndexError, LineIndex, LineScanner};

/// Answers line queries for one source by combining its [`LineIndex`] with
/// forward scans from the nearest checkpoint.
///
/// A query costs at most one checkpoint interval of lines of reading.
/// Queries beyond the indexed bytes return `None`: those line numbers are
/// still pending.
#[derive(Clone, Copy, Debug)]
pub struct LineLookup<'a> {
    index: &'a LineIndex,
    reader: &'a PositionedReader,
}

impl<'a> LineLookup<'a> {
    /// Queries `index`, reading `reader`, which must be the source and file
    /// generation the index was built from.
    pub fn new(index: &'a LineIndex, reader: &'a PositionedReader) -> Self {
        Self { index, reader }
    }

    /// Where 1-based `line` starts, or `None` if the index has no such line.
    ///
    /// # Errors
    ///
    /// Returns [`IndexError::Read`] if reading fails and
    /// [`IndexError::SourceChanged`] if the source no longer matches the index.
    pub fn line_start(
        &self,
        scanner: &mut LineScanner,
        line: u64,
    ) -> Result<Option<ByteOffset>, IndexError> {
        if line == 0 || line > self.index.line_count() {
            return Ok(None);
        }
        let checkpoint = self.index.checkpoint_for_line(line);
        if checkpoint.line == line {
            return Ok(Some(checkpoint.offset));
        }
        let terminators = self.index.line_terminators();
        let terminator = scanner
            .nth_terminator(
                self.reader,
                terminators,
                checkpoint.offset.get(),
                line - checkpoint.line,
                self.index.indexed_bytes(),
            )?
            .ok_or(IndexError::SourceChanged {
                offset: checkpoint.offset,
            })?;
        Ok(Some(ByteOffset::new(terminator + terminators.unit_len())))
    }

    /// The content of 1-based `line`, without its LF or CRLF terminator (in
    /// code units of the index's encoding), or
    /// `None` if the index has no such line. A final line without terminator
    /// runs to the end of the indexed bytes.
    ///
    /// # Errors
    ///
    /// As for [`line_start`](Self::line_start).
    pub fn line_span(
        &self,
        scanner: &mut LineScanner,
        line: u64,
    ) -> Result<Option<ByteSpan>, IndexError> {
        let Some(start) = self.line_start(scanner, line)? else {
            return Ok(None);
        };
        let terminators = self.index.line_terminators();
        let unit_len = terminators.unit_len();
        let terminator = scanner.nth_terminator(
            self.reader,
            terminators,
            start.get(),
            1,
            self.index.indexed_bytes(),
        )?;
        let end = match terminator {
            Some(lf)
                if lf >= start.get() + unit_len
                    && scanner.is_cr_at(self.reader, terminators, lf - unit_len)? =>
            {
                lf - unit_len
            }
            Some(lf) => lf,
            None => self.index.indexed_bytes(),
        };
        Ok(Some(ByteSpan::new(start, ByteOffset::new(end)).map_err(
            |_| IndexError::SourceChanged { offset: start },
        )?))
    }

    /// The 1-based number of the line containing `offset`, or `None` if
    /// `offset` is not yet indexed. A terminator, every byte of it, belongs to
    /// the line it ends; a byte order mark belongs to line 1.
    ///
    /// # Errors
    ///
    /// Returns [`IndexError::Read`] if reading fails and
    /// [`IndexError::SourceChanged`] if the source shrank.
    pub fn line_number_at(
        &self,
        scanner: &mut LineScanner,
        offset: ByteOffset,
    ) -> Result<Option<u64>, IndexError> {
        if offset.get() >= self.index.indexed_bytes() {
            return Ok(None);
        }
        let checkpoint = self.index.checkpoint_for_offset(offset);
        let terminators = scanner.count_terminators(
            self.reader,
            self.index.line_terminators(),
            checkpoint.offset.get(),
            offset.get(),
        )?;
        Ok(Some(checkpoint.line + terminators))
    }
}
