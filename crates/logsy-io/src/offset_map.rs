use std::ops::Range;

use logsy_model::{ByteOffset, ByteSpan};

/// Maps positions in decoded UTF-8 text to byte offsets in the original
/// source bytes, and back (the glossary's *offset map*).
///
/// The map is a list of runs. A run is a sequence of characters that each
/// take the same number of text bytes and of source bytes, so its size grows
/// with the number of changes in character width, not with the text length:
/// valid UTF-8 is one run of 1:1 bytes, and ASCII text decoded from UTF-16 is
/// one run of 1 text byte per 2 source bytes.
///
/// A position inside a character maps to that character's start; the end of
/// a text range maps to the end of the character containing its last byte.
/// Positions outside the decoded text or source span have no mapping.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct OffsetMap {
    origin: u64,
    runs: Vec<Run>,
    text_len: usize,
    source_len: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Run {
    text_start: usize,
    /// Relative to the map's origin.
    source_start: u64,
    text_unit: u8,
    source_unit: u8,
    count: usize,
}

impl OffsetMap {
    /// An empty map whose source starts at `origin`.
    pub(crate) fn new(origin: ByteOffset) -> Self {
        Self {
            origin: origin.get(),
            ..Self::default()
        }
    }

    /// Records `count` characters that each took `text_unit` bytes of text
    /// and `source_unit` bytes of source.
    pub(crate) fn push(&mut self, text_unit: u8, source_unit: u8, count: usize) {
        match self.runs.last_mut() {
            Some(last) if last.text_unit == text_unit && last.source_unit == source_unit => {
                last.count += count;
            }
            _ => self.runs.push(Run {
                text_start: self.text_len,
                source_start: self.source_len,
                text_unit,
                source_unit,
                count,
            }),
        }
        self.text_len += usize::from(text_unit) * count;
        self.source_len += u64::from(source_unit) * count as u64;
    }

    /// The source offset of text position `text_offset` (the start of the
    /// character containing it); the text's length maps to the end of the
    /// source span.
    pub fn source_offset(&self, text_offset: usize) -> Option<ByteOffset> {
        if text_offset == self.text_len {
            return self.absolute(self.source_len);
        }
        let (run, index) = self.run_at_text(text_offset)?;
        self.absolute(run.source_start + index * u64::from(run.source_unit))
    }

    /// The source bytes that produced the text in `text_range`, for
    /// provenance of a match or selection.
    pub fn source_span(&self, text_range: Range<usize>) -> Option<ByteSpan> {
        let start = self.source_offset(text_range.start)?;
        let end = if text_range.end <= text_range.start {
            start
        } else {
            let (run, index) = self.run_at_text(text_range.end - 1)?;
            self.absolute(run.source_start + (index + 1) * u64::from(run.source_unit))?
        };
        ByteSpan::new(start, end).ok()
    }

    /// The text position of the character containing source byte `offset`;
    /// the end of the source span maps to the text's length.
    pub fn text_offset(&self, offset: ByteOffset) -> Option<usize> {
        let relative = offset.get().checked_sub(self.origin)?;
        if relative == self.source_len {
            return Some(self.text_len);
        }
        if relative > self.source_len {
            return None;
        }
        let run = self.runs[self
            .runs
            .partition_point(|run| run.source_start <= relative)
            .checked_sub(1)?];
        let index = (relative - run.source_start) / u64::from(run.source_unit);
        Some(run.text_start + index as usize * usize::from(run.text_unit))
    }

    /// The number of runs, a measure of the map's memory use.
    pub fn run_count(&self) -> usize {
        self.runs.len()
    }

    /// The run containing text byte `text_offset` and the index of the
    /// character within it.
    fn run_at_text(&self, text_offset: usize) -> Option<(Run, u64)> {
        if text_offset >= self.text_len {
            return None;
        }
        let run = self.runs[self
            .runs
            .partition_point(|run| run.text_start <= text_offset)
            .checked_sub(1)?];
        let index = (text_offset - run.text_start) / usize::from(run.text_unit);
        Some((run, index as u64))
    }

    fn absolute(&self, relative: u64) -> Option<ByteOffset> {
        self.origin.checked_add(relative).map(ByteOffset::new)
    }
}
