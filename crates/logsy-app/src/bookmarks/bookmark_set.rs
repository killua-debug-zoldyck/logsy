use std::collections::BTreeMap;
use std::ops::Bound;

use logsy_io::ByteDigest;
use logsy_model::{FileGeneration, SourceId};
use logsy_workspace::MAX_ANNOTATION_LEN;

use crate::bookmarks::{BookmarkCheck, BookmarkEntry};
use crate::{
    Bookmark, BookmarkError, BookmarkLimit, ListedBookmark, Marked, RestoredBookmark, Toggled,
};

/// The bookmarks of one session, on physical lines and logical events of the
/// open sources, each with an optional note.
///
/// They live in memory: closing a source discards its bookmarks and dropping
/// this value discards them all. [`saved_bookmarks`](crate::saved_bookmarks)
/// takes them into a workspace, and
/// [`restore_source`](Self::restore_source) brings them back.
///
/// # Generations
///
/// Line numbers and offsets mean nothing in another file generation. The
/// owner reports each change with
/// [`generation_changed`](Self::generation_changed), which
/// [`LiveSource::apply`](crate::LiveSource::apply) does for a followed
/// source; bookmarks set before it
/// stay as they were and are listed as stale, never moved to a line of the
/// new file. Navigation visits current bookmarks only, because a stale one
/// has no place in the file now shown.
///
/// A restored bookmark is stale as well if its bytes are others than they
/// were, and unverified while its source cannot be opened; see
/// [`ListedBookmark`].
#[derive(Clone, Debug, Default)]
pub struct Bookmarks {
    limit: BookmarkLimit,
    sources: BTreeMap<SourceId, SourceBookmarks>,
    len: usize,
}

#[derive(Clone, Debug)]
struct SourceBookmarks {
    current: FileGeneration,
    marks: BTreeMap<Place, BookmarkEntry>,
}

/// Where a bookmark of one source is: its generation and line, and whether it
/// marks the event that starts there. This is also their order.
type Place = (FileGeneration, u64, bool);

fn place(marked: &Marked) -> Place {
    let position = marked.position();
    let is_event = matches!(marked, Marked::Event(_));
    (position.generation, position.line, is_event)
}

impl Bookmarks {
    /// No bookmarks yet, and at most `limit` later.
    pub fn new(limit: BookmarkLimit) -> Self {
        Self {
            limit,
            ..Self::default()
        }
    }

    /// Starts keeping bookmarks for `source`, opened at `generation`.
    ///
    /// # Errors
    ///
    /// Returns [`BookmarkError::AlreadyOpen`] if it is already open.
    pub fn open_source(
        &mut self,
        source: SourceId,
        generation: FileGeneration,
    ) -> Result<(), BookmarkError> {
        self.restore_source(source, generation, Vec::new())
    }

    /// Starts keeping bookmarks for `source`, opened at `generation`, with
    /// the ones that [`restore_bookmarks`](crate::restore_bookmarks) brought
    /// back. They may be more than the limit; none is dropped, and no new one
    /// can be added then.
    ///
    /// # Errors
    ///
    /// Returns [`BookmarkError::AlreadyOpen`] if it is already open. Close it
    /// first to restore it again, for example once its file can be opened.
    pub fn restore_source(
        &mut self,
        source: SourceId,
        generation: FileGeneration,
        restored: Vec<RestoredBookmark>,
    ) -> Result<(), BookmarkError> {
        if self.sources.contains_key(&source) {
            return Err(BookmarkError::AlreadyOpen { source });
        }
        let entries = restored.into_iter().map(|RestoredBookmark(entry)| entry);
        let marks: BTreeMap<_, _> = entries.map(|entry| (place(&entry.marked), entry)).collect();
        self.len += marks.len();
        let opened = SourceBookmarks {
            current: generation,
            marks,
        };
        self.sources.insert(source, opened);
        Ok(())
    }

    /// Discards `source` and its bookmarks. Does nothing if it is not open.
    pub fn close_source(&mut self, source: SourceId) {
        if let Some(closed) = self.sources.remove(&source) {
            self.len -= closed.marks.len();
        }
    }

    /// Records that `source` moved to `generation`, which makes its earlier
    /// bookmarks stale.
    ///
    /// # Errors
    ///
    /// Returns [`BookmarkError::UnknownSource`] if the source is not open
    /// and [`BookmarkError::StaleGeneration`] if `generation` is not later
    /// than its current one.
    pub fn generation_changed(
        &mut self,
        source: SourceId,
        generation: FileGeneration,
    ) -> Result<(), BookmarkError> {
        let slot = self.slot(source)?;
        if generation <= slot.current {
            return Err(BookmarkError::StaleGeneration {
                given: generation,
                current: slot.current,
            });
        }
        slot.current = generation;
        Ok(())
    }

    /// Bookmarks a line or an event, or removes its bookmark if it has one.
    ///
    /// # Errors
    ///
    /// Returns [`BookmarkError::UnknownSource`] if the source is not open,
    /// [`BookmarkError::StaleGeneration`] if the place belongs to another
    /// generation than the source's current one, [`BookmarkError::LineZero`]
    /// for line 0, [`BookmarkError::TooMany`] at the limit, and
    /// [`BookmarkError::Annotated`] for a bookmark with a note, which is
    /// removed only by [`remove`](Self::remove).
    pub fn toggle(&mut self, mark: impl Into<Marked>) -> Result<Toggled, BookmarkError> {
        let marked = mark.into();
        let position = marked.position();
        let max = self.limit.get();
        let full = self.len >= max;
        let slot = self.slot(position.source)?;
        if position.generation != slot.current {
            return Err(BookmarkError::StaleGeneration {
                given: position.generation,
                current: slot.current,
            });
        }
        if position.line == 0 {
            return Err(BookmarkError::LineZero);
        }
        let place = place(&marked);
        if let Some(entry) = slot.marks.get(&place) {
            if entry.annotation.is_some() {
                return Err(BookmarkError::Annotated);
            }
            slot.marks.remove(&place);
            self.len -= 1;
            return Ok(Toggled::Removed);
        }
        if full {
            return Err(BookmarkError::TooMany { max });
        }
        let entry = BookmarkEntry {
            marked,
            digest: None,
            check: BookmarkCheck::Holds,
            annotation: None,
        };
        slot.marks.insert(place, entry);
        self.len += 1;
        Ok(Toggled::Added)
    }

    /// Removes a bookmark and its note, stale or not; `false` if there is
    /// none. This is how a stale bookmark is removed, since no current line
    /// can toggle it.
    pub fn remove(&mut self, mark: impl Into<Marked>) -> bool {
        let marked = mark.into();
        let slot = self.sources.get_mut(&marked.position().source);
        let removed = slot.is_some_and(|slot| slot.marks.remove(&place(&marked)).is_some());
        self.len -= usize::from(removed);
        removed
    }

    /// Writes `note` on a bookmark, stale or not, exactly as given, in place
    /// of the one it had. An empty note removes it.
    ///
    /// # Errors
    ///
    /// Returns [`BookmarkError::NoBookmark`] if there is no such bookmark and
    /// [`BookmarkError::AnnotationTooLong`] above [`MAX_ANNOTATION_LEN`]
    /// bytes; the note it had stays.
    pub fn annotate(&mut self, mark: impl Into<Marked>, note: &str) -> Result<(), BookmarkError> {
        let entry = self.entry(mark.into()).ok_or(BookmarkError::NoBookmark)?;
        if note.len() > MAX_ANNOTATION_LEN {
            return Err(BookmarkError::AnnotationTooLong {
                len: note.len(),
                max: MAX_ANNOTATION_LEN,
            });
        }
        entry.annotation = (!note.is_empty()).then(|| note.to_owned());
        Ok(())
    }

    /// The bookmarks in `source`'s current generation without a digest of
    /// their bytes. Before saving, take one for each with
    /// [`mark_digest`](crate::mark_digest) on a worker thread.
    pub fn without_evidence(&self, source: SourceId) -> Vec<Marked> {
        let slot = self.sources.get(&source);
        let current = slot.into_iter().flat_map(SourceBookmarks::current);
        current
            .filter(|entry| entry.digest.is_none())
            .map(|entry| entry.marked)
            .collect()
    }

    /// Keeps the digest that was taken for a bookmark. Ignored if the
    /// bookmark is gone.
    pub fn evidence_taken(&mut self, marked: Marked, digest: ByteDigest) {
        if let Some(entry) = self.entry(marked) {
            entry.digest = Some(digest);
        }
    }

    /// The first bookmark after `line` in `source`'s current file
    /// generation; `None` after the last one. It does not wrap around.
    pub fn next_after(&self, source: SourceId, line: u64) -> Option<Bookmark> {
        let slot = self.sources.get(&source)?;
        let after = Bound::Excluded((slot.current, line, true));
        let end = Bound::Included((slot.current, u64::MAX, true));
        let mut next = slot.marks.range((after, end)).map(|(_, entry)| entry);
        let next = next.find(|entry| entry.check == BookmarkCheck::Holds)?;
        Some(next.marked.position())
    }

    /// The last bookmark before `line` in `source`'s current file
    /// generation; `None` before the first one. It does not wrap around.
    pub fn previous_before(&self, source: SourceId, line: u64) -> Option<Bookmark> {
        let slot = self.sources.get(&source)?;
        let start = Bound::Included((slot.current, 0, false));
        let before = Bound::Excluded((slot.current, line, false));
        let mut earlier = slot.marks.range((start, before)).map(|(_, entry)| entry);
        let previous = earlier.rfind(|entry| entry.check == BookmarkCheck::Holds)?;
        Some(previous.marked.position())
    }

    /// Every bookmark of every open source, ordered by source, generation
    /// and line, stale and unverified ones flagged.
    pub fn iter(&self) -> impl Iterator<Item = ListedBookmark<'_>> {
        self.sources.values().flat_map(|slot| {
            slot.marks.iter().map(|((generation, ..), entry)| {
                let stale = *generation != slot.current || entry.check == BookmarkCheck::Rewritten;
                ListedBookmark {
                    marked: entry.marked,
                    bookmark: entry.marked.position(),
                    stale,
                    unverified: !stale && entry.check == BookmarkCheck::Unverified,
                    annotation: entry.annotation.as_deref(),
                }
            })
        })
    }

    /// Everything known of `source`'s bookmarks, in the order of
    /// [`iter`](Self::iter).
    pub(crate) fn entries(&self, source: SourceId) -> impl Iterator<Item = &BookmarkEntry> {
        let slot = self.sources.get(&source);
        slot.into_iter().flat_map(|slot| slot.marks.values())
    }

    /// How many bookmarks there are, stale ones included.
    pub fn len(&self) -> usize {
        self.len
    }

    /// Whether there are no bookmarks.
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    fn slot(&mut self, source: SourceId) -> Result<&mut SourceBookmarks, BookmarkError> {
        self.sources
            .get_mut(&source)
            .ok_or(BookmarkError::UnknownSource { source })
    }

    fn entry(&mut self, marked: Marked) -> Option<&mut BookmarkEntry> {
        let slot = self.sources.get_mut(&marked.position().source)?;
        slot.marks.get_mut(&place(&marked))
    }
}

impl SourceBookmarks {
    /// The bookmarks whose place can be read in the current file.
    fn current(&self) -> impl Iterator<Item = &BookmarkEntry> {
        let current = (self.current, 0, false)..=(self.current, u64::MAX, true);
        let marks = self.marks.range(current).map(|(_, entry)| entry);
        marks.filter(|entry| entry.check == BookmarkCheck::Holds)
    }
}
