use logsy_io::ByteDigest;
use logsy_model::{ByteOffset, ByteSpan, FileGeneration, LineRange};

use super::state_check::{Checked, StateProblem, fits, short};
use crate::SavedPosition;

/// Most bookmarks in a saved investigation: as many as a session can be set
/// to hold.
pub const MAX_SAVED_BOOKMARKS: usize = 1_000_000;

/// Longest note on a bookmark, in bytes: several pages.
pub const MAX_ANNOTATION_LEN: usize = 16 * 1024;

/// A bookmark of a saved investigation, with its note. It holds where
/// the bookmark is and a digest of what was there, never the log text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SavedBookmark {
    /// The source's place in [`SavedInvestigation::sources`](crate::SavedInvestigation::sources).
    pub source: usize,
    /// What is marked.
    pub mark: SavedMark,
    /// A digest of the first bytes that are marked, to notice that they
    /// changed. `None` if they could not be read.
    pub digest: Option<ByteDigest>,
    /// Whether those bytes were found to be others than when the bookmark was
    /// set, in the same file generation.
    pub rewritten: bool,
    /// The user's note, exactly as written; never empty.
    pub annotation: Option<String>,
}

/// What a saved bookmark marks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SavedMark {
    /// A physical line.
    Line(SavedPosition),
    /// A logical event.
    Event {
        /// The file generation.
        generation: FileGeneration,
        /// The event's bytes.
        span: ByteSpan,
        /// Its lines.
        lines: LineRange,
    },
}

impl SavedMark {
    /// The file generation, the first line and whether it is an event: the
    /// order of the bookmarks of one source, in which no two are equal.
    fn order(&self) -> (FileGeneration, u64, bool) {
        match self {
            Self::Line(position) => (position.generation, position.line, false),
            Self::Event {
                generation, lines, ..
            } => (*generation, lines.first(), true),
        }
    }

    /// The first byte that is marked.
    fn start(&self) -> ByteOffset {
        match self {
            Self::Line(position) => position.offset,
            Self::Event { span, .. } => span.start(),
        }
    }
}

/// Checks `bookmarks` of an investigation with `sources` sources, and returns
/// the length of their notes.
pub(super) fn check_bookmarks(
    bookmarks: &[SavedBookmark],
    sources: usize,
) -> Result<usize, StateProblem> {
    let mut notes = 0;
    for (index, bookmark) in bookmarks.iter().enumerate() {
        let at = format!("bookmarks[{index}]");
        if bookmark.source >= sources {
            let reason = "it is not a source of the investigation";
            return Err(StateProblem::new(format!("{at}.source"), reason));
        }
        check_mark(&at, bookmark)?;
        let note = bookmark.annotation.as_ref().map_or(0, String::len);
        if bookmark.annotation.is_some() && note == 0 {
            let reason = "an empty note is stored as no note";
            return Err(StateProblem::new(format!("{at}.annotation"), reason));
        }
        short(&format!("{at}.annotation"), note, MAX_ANNOTATION_LEN)?;
        notes += note;
    }
    let order = |bookmark: &SavedBookmark| (bookmark.source, bookmark.mark.order());
    let unordered = bookmarks
        .windows(2)
        .position(|pair| order(&pair[0]) >= order(&pair[1]));
    match unordered {
        Some(index) => Err(StateProblem::new(
            format!("bookmarks[{}]", index + 1),
            "bookmarks must be ordered by source, generation and line, each once",
        )),
        None => Ok(notes),
    }
}

fn check_mark(at: &str, bookmark: &SavedBookmark) -> Checked {
    let last_byte = match bookmark.mark {
        SavedMark::Line(position) => {
            if position.line == 0 {
                let reason = "line numbers start at 1";
                return Err(StateProblem::new(format!("{at}.first_line"), reason));
            }
            fits(&format!("{at}.first_line"), position.line)?;
            None
        }
        SavedMark::Event { span, lines, .. } => {
            fits(&format!("{at}.line_count"), lines.last())?;
            Some(span.end())
        }
    };
    let end = last_byte.unwrap_or(bookmark.mark.start());
    fits(&format!("{at}.span_end"), end.get())?;
    let Some(digest) = bookmark.digest else {
        return Ok(());
    };
    fits(&format!("{at}.digest_end"), digest.span.end().get())?;
    let beyond = last_byte.is_some_and(|last| digest.span.end() > last);
    if digest.span.start() != bookmark.mark.start() || beyond {
        let reason = "it is not of the bytes that are marked";
        return Err(StateProblem::new(format!("{at}.digest"), reason));
    }
    Ok(())
}
