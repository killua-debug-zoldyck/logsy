use std::error::Error;
use std::fmt;

use logsy_index::{CheckpointInterval, FollowedIndex, IndexError};
use logsy_io::{FollowEvent, ResetReason, ResolvedEncoding};
use logsy_model::{FileGeneration, SourceId};
use logsy_workspace::SavedSourceView;

use crate::{BookmarkError, Bookmarks, FollowView};

/// One growing source as the application keeps it: the line index of its
/// current file generation and the state of its view.
///
/// Every `FollowEvent` goes through [`apply`](Self::apply), the one place
/// where the index, the view and the bookmarks learn about a new generation,
/// so that none of them can be left on an old one.
#[derive(Debug)]
pub struct LiveSource {
    source: SourceId,
    index: FollowedIndex,
    view: FollowView,
}

impl LiveSource {
    /// `source`, opened at `generation` in `encoding`, with nothing read yet
    /// and its view following.
    pub fn new(
        source: SourceId,
        generation: FileGeneration,
        interval: CheckpointInterval,
        encoding: ResolvedEncoding,
    ) -> Self {
        let mut index = FollowedIndex::new(generation, interval, encoding);
        index.skip_byte_order_mark();
        Self {
            source,
            index,
            view: FollowView::new(source, generation),
        }
    }

    /// `source`, opened again at `generation` with the view of a saved tab.
    /// `changed` is what
    /// [`ReopenedSource::changed`](crate::ReopenedSource::changed) says: if
    /// the file is not the one that was saved, the anchor is stale.
    pub fn restored(
        source: SourceId,
        generation: FileGeneration,
        interval: CheckpointInterval,
        encoding: ResolvedEncoding,
        saved: &SavedSourceView,
        changed: Option<ResetReason>,
    ) -> Self {
        Self {
            view: FollowView::restored(source, generation, saved, changed),
            ..Self::new(source, generation, interval, encoding)
        }
    }

    /// Takes over one event of this source's follower. The source must be
    /// open in `bookmarks`.
    ///
    /// # Errors
    ///
    /// Returns a [`LiveSourceError`] for bytes or a reset of a generation
    /// that is not the next expected one, and if the bookmarks do not know the
    /// source. Nothing is changed then.
    pub fn apply(
        &mut self,
        event: &FollowEvent<'_>,
        bookmarks: &mut Bookmarks,
    ) -> Result<(), LiveSourceError> {
        if let FollowEvent::Reset { generation, .. } = *event {
            // First, because it can refuse; the index and the view are
            // always on the generation the bookmarks are on.
            bookmarks.generation_changed(self.source, generation)?;
        }
        self.follow(event)
    }

    /// Takes over one event without telling any bookmarks, for a thread that
    /// follows files while the bookmarks belong to the window. Whoever keeps
    /// them compares generations instead.
    ///
    /// # Errors
    ///
    /// Returns a [`LiveSourceError`] for bytes or a reset of a generation
    /// that is not the next expected one. Nothing is changed then.
    pub fn follow(&mut self, event: &FollowEvent<'_>) -> Result<(), LiveSourceError> {
        match *event {
            FollowEvent::Appended {
                generation, bytes, ..
            } => {
                self.index.append(generation, bytes)?;
                self.view.grew(self.index.index(generation)?);
            }
            FollowEvent::Reset {
                generation,
                reason,
                encoding,
            } => {
                self.index.reset(generation, encoding)?;
                self.index.skip_byte_order_mark();
                self.view.reset(generation, reason);
            }
            FollowEvent::Idle { .. } => self.view.set_missing(false),
            FollowEvent::Missing => self.view.set_missing(true),
        }
        Ok(())
    }

    /// The source.
    pub fn source(&self) -> SourceId {
        self.source
    }

    /// The line index of the current file generation.
    pub fn index(&self) -> &FollowedIndex {
        &self.index
    }

    /// What the view shows.
    pub fn view(&self) -> &FollowView {
        &self.view
    }

    /// The view, to pause and resume it.
    pub fn view_mut(&mut self) -> &mut FollowView {
        &mut self.view
    }
}

/// Why a [`LiveSource`] refused an event.
#[derive(Debug)]
#[non_exhaustive]
pub enum LiveSourceError {
    /// The line index refused it.
    Index(IndexError),
    /// The bookmarks refused it.
    Bookmarks(BookmarkError),
}

impl fmt::Display for LiveSourceError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Index(error) => error.fmt(formatter),
            Self::Bookmarks(error) => error.fmt(formatter),
        }
    }
}

impl Error for LiveSourceError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Index(error) => Some(error),
            Self::Bookmarks(error) => Some(error),
        }
    }
}

impl From<IndexError> for LiveSourceError {
    fn from(error: IndexError) -> Self {
        Self::Index(error)
    }
}

impl From<BookmarkError> for LiveSourceError {
    fn from(error: BookmarkError) -> Self {
        Self::Bookmarks(error)
    }
}
