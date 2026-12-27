use logsy_io::{
    DEFAULT_MAX_READ_LEN, PositionedReader, ReadError, ResolvedEncoding, character_start_at,
    read_text_prefix,
};
use logsy_model::{ByteOffset, ByteSpan, CancellationToken, FileGeneration};

use crate::{CopyLimit, Selection, SelectionError};

/// The longest character of any supported encoding, in bytes. A smaller read
/// could never take a whole character.
const LONGEST_CHARACTER: usize = 4;

/// How [`copy_selection`] ended.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CopyOutcome {
    /// The whole selection.
    Copied(CopiedText),
    /// The token was cancelled; there is no text.
    Cancelled,
}

/// Selected text, ready for the clipboard.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CopiedText {
    /// The text, with the line endings of the file. Each invalid byte
    /// sequence of the source is one U+FFFD.
    pub text: String,
    /// How many invalid sequences were replaced. If it is not 0, the text is
    /// not what the file holds, and the user must be told.
    pub replaced: u64,
    /// The bytes copied: the selection, with each end moved to the start of
    /// the character it was in.
    pub span: ByteSpan,
}

/// Reads `selection`'s bytes and decodes them to text.
///
/// `current` is the source's generation now and `reader` and `encoding` are
/// that generation's. The selection is read in pieces of at most the
/// reader's read limit, and `cancel` is checked before each, so memory is one
/// piece plus the text: at most three times `limit`, when every byte is
/// invalid. Run it as a task, not on the UI thread.
///
/// # Errors
///
/// Returns [`SelectionError::StaleGeneration`] if the selection is of
/// another generation, [`SelectionError::TooLarge`] (before reading) if it is
/// longer than `limit`, [`SelectionError::SourceChanged`] if the source ends
/// before it does, and [`SelectionError::Read`] if reading fails or the read
/// limit is too small for one character.
pub fn copy_selection(
    reader: &PositionedReader,
    encoding: ResolvedEncoding,
    current: FileGeneration,
    selection: &Selection,
    limit: CopyLimit,
    cancel: &CancellationToken,
) -> Result<CopyOutcome, SelectionError> {
    selection.check(current)?;
    let len = reader.current_len()?;
    if selection.end().get() > len {
        return Err(SelectionError::SourceChanged {
            offset: ByteOffset::new(len),
        });
    }
    let start = character_start_at(reader, encoding, selection.start())?;
    let end = character_start_at(reader, encoding, selection.end())?;
    let span = ByteSpan::new(start, end).map_err(ReadError::from)?;
    if span.len() > limit.get() {
        return Err(SelectionError::TooLarge {
            bytes: span.len(),
            max: limit.get(),
        });
    }
    let max_read = reader.limits().max_read_len();
    if max_read < LONGEST_CHARACTER {
        return Err(SelectionError::Read(ReadError::ReadTooLarge {
            requested: LONGEST_CHARACTER as u64,
            limit: max_read,
        }));
    }
    let piece_len = max_read.min(DEFAULT_MAX_READ_LEN);
    let mut copied = CopiedText {
        text: String::new(),
        replaced: 0,
        span,
    };
    let mut next = start;
    while next < end {
        if cancel.is_cancelled() {
            return Ok(CopyOutcome::Cancelled);
        }
        let rest = ByteSpan::new(next, end).map_err(ReadError::from)?;
        let piece = read_text_prefix(reader, rest, encoding.encoding, piece_len)?;
        if piece.read.is_empty() {
            // The source ends here now.
            return Err(SelectionError::SourceChanged { offset: next });
        }
        copied.text.push_str(piece.text.text());
        copied.replaced += piece.text.replaced();
        next = piece.read.end();
    }
    Ok(CopyOutcome::Copied(copied))
}
