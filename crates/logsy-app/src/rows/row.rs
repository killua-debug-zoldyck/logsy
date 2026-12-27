use logsy_io::DecodedText;
use logsy_model::ByteOffset;
use logsy_parser::LevelInLine;

/// One physical line as a view shows it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub(super) start: ByteOffset,
    pub(super) line: Option<u64>,
    pub(super) text: DecodedText,
    /// How much of `text` is the line, without its terminator.
    pub(super) shown: usize,
    pub(super) cut_off: bool,
    pub(super) end: RowEnd,
    pub(super) level: Option<LevelInLine>,
}

/// Where a row's line ends.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RowEnd {
    /// It has its terminator, and the next line begins here.
    NextLine(ByteOffset),
    /// The source ended here, without a terminator, when the row was read.
    /// The writer may still extend the line.
    EndOfSource(ByteOffset),
    /// Not found yet: the line is very long, and a task still looks for it.
    Unknown,
}

impl Row {
    /// The line's first byte.
    pub fn start(&self) -> ByteOffset {
        self.start
    }

    /// The 1-based line number, or `None` if it is not known yet. It is never
    /// a guess.
    pub fn line(&self) -> Option<u64> {
        self.line
    }

    /// The text, without the line's terminator. Invalid bytes appear as
    /// U+FFFD. It can hold any other character, control characters included.
    pub fn text(&self) -> &str {
        self.text.text().get(..self.shown).unwrap_or_default()
    }

    /// The word in the text that says how serious the line is, if
    /// [`find_level`](logsy_parser::find_level) is sure of one.
    pub fn level(&self) -> Option<&LevelInLine> {
        self.level.as_ref()
    }

    /// Whether the line is longer than its text here.
    pub fn is_cut_off(&self) -> bool {
        self.cut_off
    }

    /// Where the line ends.
    pub fn end(&self) -> RowEnd {
        self.end
    }

    /// The source byte of the character at `text_offset` in the text, or of
    /// the first byte after the text if it is the text's length.
    pub fn source_offset(&self, text_offset: usize) -> Option<ByteOffset> {
        if text_offset > self.shown {
            return None;
        }
        self.text.map().source_offset(text_offset)
    }

    /// Where the character of source byte `offset` is in the text. Bytes of
    /// the terminator are at its end. `None` outside the row's text.
    pub fn text_offset(&self, offset: ByteOffset) -> Option<usize> {
        let at = self.text.map().text_offset(offset)?;
        Some(at.min(self.shown))
    }

    /// Where the next line begins, if this one is complete.
    pub(super) fn next(&self) -> Option<u64> {
        match self.end {
            RowEnd::NextLine(next) => Some(next.get()),
            RowEnd::EndOfSource(_) | RowEnd::Unknown => None,
        }
    }

    /// Memory of the row, for the cache's bound.
    pub(super) fn cost(&self) -> usize {
        size_of::<Self>() + text_cost(&self.text)
    }
}

/// Heap memory of decoded text. The map back to the bytes can be far larger
/// than the text, when valid and invalid bytes alternate.
pub(super) fn text_cost(text: &DecodedText) -> usize {
    /// One run of the map, rounded up.
    const RUN_BYTES: usize = 48;
    text.text().len() + text.map().run_count() * RUN_BYTES
}
