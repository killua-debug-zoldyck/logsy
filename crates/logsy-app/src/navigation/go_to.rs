use logsy_index::{IndexError, LineIndex, LineLookup, LineScanner};
use logsy_io::character_start_at;
use logsy_model::ByteOffset;

use crate::{IndexedSource, LinePosition};

/// The answer to "go to line N".
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LineTarget {
    /// The line, at its first byte.
    At(LinePosition),
    /// Line numbers start at 1, so there is no line 0.
    LineZero,
    /// The whole source is indexed and has fewer lines.
    PastEnd {
        /// Its last line, or 0 if it has none (an empty source).
        last_line: u64,
    },
    /// Not among the lines indexed so far. Whether it exists is not known
    /// yet: ask again as the index grows. A source that ends inside a
    /// character stays in this state, because the writer may be completing
    /// it.
    Pending {
        /// Lines indexed so far.
        indexed_lines: u64,
        /// Bytes indexed so far.
        indexed_bytes: u64,
    },
    /// The scanner's token was cancelled.
    Cancelled,
}

/// The answer to "go to byte offset N".
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OffsetTarget {
    /// The character that contains the offset, in its line.
    At {
        /// The line. A terminator belongs to the line it ends.
        line: LinePosition,
        /// The character's first byte: the offset itself, or an earlier one
        /// if it was inside a multi-byte character or a UTF-16 code unit. An
        /// offset inside the byte order mark gives the first character.
        character: ByteOffset,
    },
    /// The offset exists but is not indexed yet, so its line number is not
    /// known. A view can still scroll to the character.
    Pending {
        /// As for [`At`](Self::At).
        character: ByteOffset,
        /// Bytes indexed so far.
        indexed_bytes: u64,
    },
    /// The source has no byte at the offset, or no text at all.
    PastEnd {
        /// Its length now.
        len: u64,
    },
    /// The scanner's token was cancelled.
    Cancelled,
}

/// Finds 1-based `line`.
///
/// Reads at most one checkpoint interval of lines, in pieces of `scanner`'s
/// chunk length. Lines can be very long, so run it as a task with a
/// [cancellable](LineScanner::cancelled_by) scanner, not on the UI thread.
///
/// # Errors
///
/// Returns [`IndexError::StaleGeneration`] if `source.generation` is no
/// longer the index's, [`IndexError::SourceChanged`] if the source became
/// shorter than its index, and [`IndexError::Read`] if reading fails.
pub fn go_to_line(
    source: &IndexedSource<'_>,
    scanner: &mut LineScanner,
    line: u64,
) -> Result<LineTarget, IndexError> {
    let index = source.index.index(source.generation)?;
    if line == 0 {
        return Ok(LineTarget::LineZero);
    }
    if line > index.line_count() {
        return Ok(if index.indexed_bytes() < checked_len(source, index)? {
            LineTarget::Pending {
                indexed_lines: index.line_count(),
                indexed_bytes: index.indexed_bytes(),
            }
        } else {
            LineTarget::PastEnd {
                last_line: index.line_count(),
            }
        });
    }
    match LineLookup::new(index, source.reader).line_start(scanner, line) {
        Ok(Some(offset)) => Ok(LineTarget::At(position(source, line, offset))),
        // The line is within the index's count, so it has a start.
        Ok(None) => Err(IndexError::SourceChanged {
            offset: ByteOffset::new(index.indexed_bytes()),
        }),
        Err(IndexError::Cancelled) => Ok(LineTarget::Cancelled),
        Err(error) => Err(error),
    }
}

/// Finds the character at byte `offset` and its line.
///
/// Reads as [`go_to_line`] does, and belongs on a worker thread for the same
/// reason.
///
/// # Errors
///
/// As for [`go_to_line`].
pub fn go_to_offset(
    source: &IndexedSource<'_>,
    scanner: &mut LineScanner,
    offset: ByteOffset,
) -> Result<OffsetTarget, IndexError> {
    let index = source.index.index(source.generation)?;
    let len = checked_len(source, index)?;
    let content_start = index.encoding().content_start.get();
    if offset.get() >= len || len <= content_start {
        return Ok(OffsetTarget::PastEnd { len });
    }
    let character = character_start_at(source.reader, index.encoding(), offset)?;
    let lookup = LineLookup::new(index, source.reader);
    let found = lookup
        .line_number_at(scanner, character)
        .and_then(|line| match line {
            Some(line) => Ok(lookup
                .line_start(scanner, line)?
                .map(|start| position(source, line, start))),
            None => Ok(None),
        });
    match found {
        Ok(Some(line)) => Ok(OffsetTarget::At { line, character }),
        Ok(None) => Ok(OffsetTarget::Pending {
            character,
            indexed_bytes: index.indexed_bytes(),
        }),
        Err(IndexError::Cancelled) => Ok(OffsetTarget::Cancelled),
        Err(error) => Err(error),
    }
}

/// The source's length now, unless it is shorter than what was indexed.
fn checked_len(source: &IndexedSource<'_>, index: &LineIndex) -> Result<u64, IndexError> {
    let len = source.reader.current_len()?;
    if len < index.indexed_bytes() {
        return Err(IndexError::SourceChanged {
            offset: ByteOffset::new(len),
        });
    }
    Ok(len)
}

fn position(source: &IndexedSource<'_>, line: u64, offset: ByteOffset) -> LinePosition {
    LinePosition {
        source: source.source,
        generation: source.generation,
        line,
        offset,
    }
}
