use logsy_io::{ByteDigest, ReadError};
use logsy_model::{CancellationToken, EventRef, Provenance, SourceId};
use logsy_workspace::{SavedBookmark, SavedInvestigation, SavedMark, SavedPosition};

use crate::bookmarks::{BookmarkCheck, BookmarkEntry};
use crate::{Bookmarks, LinePosition, Marked, ReopenedSource, RestoredBookmark};

/// Every bookmark with its note, for a workspace. `sources` are the sources of
/// the investigation in its order; bookmarks of others are left out.
///
/// Stale and unverified bookmarks are saved as they are. To let a later
/// session recognise the others by their own bytes too, take digests first
/// ([`Bookmarks::without_evidence`]).
pub fn saved_bookmarks(bookmarks: &Bookmarks, sources: &[SourceId]) -> Vec<SavedBookmark> {
    let mut saved = Vec::new();
    for (place, source) in sources.iter().enumerate() {
        saved.extend(bookmarks.entries(*source).map(|entry| SavedBookmark {
            source: place,
            mark: saved_mark(entry.marked),
            digest: entry.digest,
            rewritten: entry.check == BookmarkCheck::Rewritten,
            annotation: entry.annotation.clone(),
        }));
    }
    saved
}

fn saved_mark(marked: Marked) -> SavedMark {
    match marked {
        Marked::Line(line) => SavedMark::Line(SavedPosition {
            generation: line.generation,
            line: line.line,
            offset: line.offset,
        }),
        Marked::Event(event) => SavedMark::Event {
            generation: event.provenance().generation(),
            span: event.span(),
            lines: event.lines(),
        },
    }
}

/// The bookmarks of the source at `place` of a saved investigation, which is
/// `source` in this session, compared with its log.
///
/// `reopened` is what [`restore_source`](crate::restore_source) gave, or
/// `None` if the source could not be opened. A bookmark is **current** only if
/// all of this holds:
///
/// - the file is the one that was saved and at most grew: the same file
///   identity (exact or degraded) and the same last bytes of then, which is
///   what keeps [`ReopenedSource::generation`];
/// - the bookmark is of that generation;
/// - the digest of its own first bytes is the same, if one was taken.
///
/// Otherwise it is **stale**: kept with its place and note, flagged, and never
/// moved. If the source could not be opened it is kept as **unverified**.
///
/// Reads at most 1 KiB for each bookmark; run it as a task. `None` if
/// `cancel` was cancelled, which is checked before each.
///
/// # Errors
///
/// Returns the [`ReadError`] if the source cannot be read. Call it again
/// without `reopened` then, so that no bookmark is lost.
pub fn restore_bookmarks(
    saved: &SavedInvestigation,
    place: usize,
    source: SourceId,
    reopened: Option<&ReopenedSource>,
    cancel: &CancellationToken,
) -> Result<Option<Vec<RestoredBookmark>>, ReadError> {
    let mut restored = Vec::new();
    for bookmark in saved.bookmarks.iter().filter(|one| one.source == place) {
        if cancel.is_cancelled() {
            return Ok(None);
        }
        restored.push(RestoredBookmark(BookmarkEntry {
            marked: marked(bookmark.mark, source),
            digest: bookmark.digest,
            check: check(bookmark, reopened)?,
            annotation: bookmark.annotation.clone(),
        }));
    }
    Ok(Some(restored))
}

pub(crate) fn marked(mark: SavedMark, source: SourceId) -> Marked {
    match mark {
        SavedMark::Line(position) => Marked::Line(LinePosition {
            source,
            generation: position.generation,
            line: position.line,
            offset: position.offset,
        }),
        SavedMark::Event {
            generation,
            span,
            lines,
        } => Marked::Event(EventRef::new(
            Provenance::new(source, generation, span),
            lines,
        )),
    }
}

/// What can be said of the bytes of `bookmark`. Of another generation than the
/// source's, nothing can, and it is stale for that.
fn check(
    bookmark: &SavedBookmark,
    reopened: Option<&ReopenedSource>,
) -> Result<BookmarkCheck, ReadError> {
    if bookmark.rewritten {
        return Ok(BookmarkCheck::Rewritten);
    }
    let Some(reopened) = reopened else {
        return Ok(BookmarkCheck::Unverified);
    };
    let generation = match bookmark.mark {
        SavedMark::Line(position) => position.generation,
        SavedMark::Event { generation, .. } => generation,
    };
    let Some(digest) = bookmark
        .digest
        .filter(|_| generation == reopened.generation)
    else {
        return Ok(BookmarkCheck::Holds);
    };
    let now = ByteDigest::of(&reopened.source.reader, digest.span)?;
    Ok(if now == Some(digest) {
        BookmarkCheck::Holds
    } else {
        BookmarkCheck::Rewritten
    })
}
