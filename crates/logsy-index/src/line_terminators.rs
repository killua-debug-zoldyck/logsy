use std::ops::ControlFlow;

use logsy_io::{ResolvedEncoding, SourceEncoding};

/// The widest code unit of a supported encoding, in bytes (UTF-16).
pub(crate) const MAX_UNIT_LEN: usize = 2;

/// How LF and CR are encoded in one source, and where its code units start.
///
/// A terminator is a whole code unit at a code-unit boundary: in UTF-16 the
/// LF unit is `0A 00` (LE) or `00 0A` (BE) at an even distance from the
/// content start, so the byte 0x0A inside another unit, or a pair of bytes
/// straddling two units, is content. Bytes before the content start (a byte
/// order mark) belong to no line and are never searched.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct LineTerminators {
    encoding: ResolvedEncoding,
    unit_len: usize,
    lf: [u8; MAX_UNIT_LEN],
    cr: [u8; MAX_UNIT_LEN],
}

impl LineTerminators {
    pub(crate) fn new(encoding: ResolvedEncoding) -> Self {
        let (unit_len, lf, cr) = match encoding.encoding {
            SourceEncoding::Utf8 => (1, [b'\n', 0], [b'\r', 0]),
            SourceEncoding::Utf16Le => (2, [b'\n', 0], [b'\r', 0]),
            SourceEncoding::Utf16Be => (2, [0, b'\n'], [0, b'\r']),
        };
        Self {
            encoding,
            unit_len,
            lf,
            cr,
        }
    }

    pub(crate) fn encoding(&self) -> ResolvedEncoding {
        self.encoding
    }

    /// Where the first line starts: after any byte order mark.
    pub(crate) fn content_start(&self) -> u64 {
        self.encoding.content_start.get()
    }

    /// Bytes per code unit, which is also the length of a terminator unit.
    pub(crate) fn unit_len(&self) -> u64 {
        self.unit_len as u64
    }

    /// `len` rounded down to whole code units, but at least one unit.
    pub(crate) fn whole_units(&self, len: usize) -> usize {
        (len - len % self.unit_len).max(self.unit_len)
    }

    /// The code-unit boundary at or before `offset`, and not before the
    /// content start.
    pub(crate) fn align_down(&self, offset: u64) -> u64 {
        let start = self.content_start();
        if offset <= start {
            return start;
        }
        offset - (offset - start) % self.unit_len()
    }

    /// The code-unit boundary at or after `offset`, and not before the
    /// content start.
    pub(crate) fn align_up(&self, offset: u64) -> u64 {
        let aligned = self.align_down(offset);
        if aligned == offset || offset <= self.content_start() {
            aligned
        } else {
            aligned.saturating_add(self.unit_len())
        }
    }

    pub(crate) fn is_cr(&self, unit: &[u8]) -> bool {
        unit == &self.cr[..self.unit_len]
    }

    /// The byte that begins an incomplete code unit at the end of `chunk`,
    /// which starts at source offset `start`, if there is one.
    pub(crate) fn trailing_partial_unit(&self, start: u64, chunk: &[u8]) -> Option<u8> {
        let end = start.saturating_add(chunk.len() as u64);
        if end <= self.content_start() || self.align_down(end) == end {
            return None;
        }
        chunk.last().copied()
    }

    /// Whether the code unit made of `first` and `second` is LF.
    pub(crate) fn is_split_lf(&self, first: u8, second: u8) -> bool {
        self.unit_len == 2 && [first, second] == self.lf
    }

    /// Calls `visit` with the offset of every LF unit that lies wholly within
    /// `chunk`, which starts at source offset `start`, in order, until it
    /// breaks.
    pub(crate) fn for_each_lf<T>(
        &self,
        start: u64,
        chunk: &[u8],
        mut visit: impl FnMut(u64) -> ControlFlow<T>,
    ) -> ControlFlow<T> {
        let first = self.first_unit(start, chunk);
        if self.unit_len == 1 {
            for (position, _) in chunk
                .iter()
                .enumerate()
                .skip(first)
                .filter(|(_, byte)| **byte == b'\n')
            {
                visit(start + position as u64)?;
            }
        } else {
            for position in unit_positions(first, chunk.len()) {
                if chunk[position..position + MAX_UNIT_LEN] == self.lf {
                    visit(start + position as u64)?;
                }
            }
        }
        ControlFlow::Continue(())
    }

    /// The offset of the last LF unit that lies wholly within `chunk`, which
    /// starts at source offset `start`.
    pub(crate) fn last_lf(&self, start: u64, chunk: &[u8]) -> Option<u64> {
        let first = self.first_unit(start, chunk);
        let position = if self.unit_len == 1 {
            chunk
                .get(first..)?
                .iter()
                .rposition(|byte| *byte == b'\n')
                .map(|position| first + position)
        } else {
            unit_positions(first, chunk.len())
                .rev()
                .find(|&position| chunk[position..position + MAX_UNIT_LEN] == self.lf)
        };
        position.map(|position| start + position as u64)
    }

    /// The index in `chunk` of its first code-unit boundary at or after the
    /// content start; `chunk.len()` if there is none.
    fn first_unit(&self, start: u64, chunk: &[u8]) -> usize {
        let first = self.align_up(start) - start;
        usize::try_from(first).map_or(chunk.len(), |first| first.min(chunk.len()))
    }
}

/// Indexes of the two-byte units that lie wholly within a chunk of `len`
/// bytes, from the boundary `first`.
fn unit_positions(first: usize, len: usize) -> impl DoubleEndedIterator<Item = usize> {
    (first..len.saturating_sub(MAX_UNIT_LEN - 1)).step_by(MAX_UNIT_LEN)
}
