use std::sync::Arc;

use logsy_io::{PositionedReader, ResolvedEncoding};
use logsy_model::ByteOffset;

use super::searching::{BOOKMARK_TEXTS, SearchAnswer};
use crate::line_start::read_line_start;
use crate::list_texts::ListTexts;
use crate::{
    Bookmark, BookmarkError, LineStart, ListedBookmark, Marked, OpenView, RowSlot, Step, TabId,
    TaskOutcome, Toggled, Workbench,
};

/// What to say about the last thing done with bookmarks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BookmarkNotice {
    /// There was no further bookmark, so it is the first one of the file.
    WentOnFromStart,
    /// There was no earlier bookmark, so it is the last one of the file.
    WentOnFromEnd,
    /// The file has no bookmark to go to.
    NoneInFile,
    /// No line is marked that could get a bookmark.
    NoLineMarked,
    /// The line's number is not known yet, and a bookmark needs it.
    NumberUnknown,
    /// The bookmark is of an older file, or its text is another one now.
    Stale,
    /// Nobody knows whether the bookmark still holds, because its file could
    /// not be opened.
    Unverified,
    /// The bookmark was not set or removed.
    Refused(BookmarkError),
}

/// What the user does with bookmarks, besides the bookmarks themselves.
#[derive(Default)]
pub(super) struct Bookmarking {
    draft: Option<NoteDraft>,
    /// A bookmark to go to, once its tab is shown.
    going_to: Option<(TabId, Bookmark)>,
    /// The bookmark that the user went to last.
    last: Option<Bookmark>,
    notice: Option<BookmarkNotice>,
    texts: ListTexts<Marked, LineStart>,
}

/// Setting bookmarks, going to them and listing them. The bookmarks are the
/// session's ([`Session::bookmarks`](crate::Session::bookmarks)).
impl Workbench {
    /// Sets or removes the bookmark of the marked line, the one that holds the
    /// active end of the selection.
    pub fn toggle_marked_line(&mut self) {
        let marked = self.view().and_then(|view| {
            let selection = view.selection()?;
            (selection.generation() == view.rows.generation())
                .then(|| view.rows.row_with(selection.active()))
                .map(|row| row.map(|row| row.start()))
        });
        match marked {
            Some(Some(start)) => self.toggle_line(start),
            // It is far away, and its rows are not there.
            Some(None) => self.bookmarking.notice = Some(BookmarkNotice::NumberUnknown),
            None => self.bookmarking.notice = Some(BookmarkNotice::NoLineMarked),
        }
    }

    /// Sets or removes the bookmark of the line that starts at `start` in the
    /// file that is shown.
    pub fn toggle_line(&mut self, start: ByteOffset) {
        let Some(view) = self.view() else {
            return;
        };
        let (source, generation) = (view.source.id(), view.rows.generation());
        // One that is there is found by its place, also where the rows have
        // no numbers.
        let there = view.bookmarks.iter().find(|one| {
            let at = one.bookmark;
            matches!(one.marked, Marked::Line(_))
                && (at.source, at.generation, at.offset) == (source, generation, start)
        });
        let position = match there {
            Some(there) => Some(there.bookmark),
            None => line_of(&view, start).map(|line| Bookmark {
                source,
                generation,
                line,
                offset: start,
            }),
        };
        let Some(position) = position else {
            self.bookmarking.notice = Some(BookmarkNotice::NumberUnknown);
            return;
        };
        self.bookmarking.notice = match self.session.bookmarks_mut().toggle(position) {
            Ok(Toggled::Added | Toggled::Removed) => None,
            Err(refused) => Some(BookmarkNotice::Refused(refused)),
        };
    }

    /// Goes to the next or the previous bookmark of the file that is shown,
    /// from the marked line if it is in view, or else from the first line in
    /// view. At the ends it goes on at the other one, and says so.
    pub fn step_bookmark(&mut self, way: Step) {
        let last = self.bookmarking.last;
        let Some(view) = self.view() else {
            return;
        };
        let Some(line) = line_to_step_from(&view, last, way) else {
            self.bookmarking.notice = Some(BookmarkNotice::NumberUnknown);
            return;
        };
        let (tab, source) = (view.tab, view.source.id());
        let bookmarks = view.bookmarks;
        let (near, other_end, went_on) = match way {
            Step::Next => (
                bookmarks.next_after(source, line),
                bookmarks.next_after(source, 0),
                BookmarkNotice::WentOnFromStart,
            ),
            Step::Previous => (
                bookmarks.previous_before(source, line),
                bookmarks.previous_before(source, u64::MAX),
                BookmarkNotice::WentOnFromEnd,
            ),
        };
        let (to, notice) = match (near, other_end) {
            (Some(near), _) => (near, None),
            (None, Some(other)) => (other, Some(went_on)),
            (None, None) => {
                self.bookmarking.notice = Some(BookmarkNotice::NoneInFile);
                return;
            }
        };
        self.bookmarking.notice = notice;
        self.bookmarking.going_to = Some((tab, to));
        self.go_to_waiting_bookmark();
    }

    /// Goes to a bookmark of the list, in the tab of its file. Not to one that
    /// is stale: [`take_bookmark_notice`](Self::take_bookmark_notice) says so.
    pub fn go_to_bookmark(&mut self, marked: Marked) {
        let listed = self.session.bookmarks().iter();
        let listed = listed.into_iter().find(|one| one.marked == marked);
        let Some((bookmark, is_stale, is_unverified)) =
            listed.map(|one| (one.bookmark, one.stale, one.unverified))
        else {
            return;
        };
        if is_stale || is_unverified {
            self.bookmarking.notice = Some(if is_stale {
                BookmarkNotice::Stale
            } else {
                BookmarkNotice::Unverified
            });
            return;
        }
        let tabs = self.session.tabs();
        let shows = |tab: &&crate::Tab| tab.source() == Some(bookmark.source);
        // The tab that is shown, if it is one of several on the file.
        let active = self.session.active();
        let tab = tabs
            .iter()
            .filter(shows)
            .find(|tab| Some(tab.id()) == active)
            .or(tabs.iter().find(shows))
            .map(|tab| tab.id());
        let Some(tab) = tab else {
            return;
        };
        self.session.activate(tab);
        self.bookmarking.notice = None;
        self.bookmarking.going_to = Some((tab, bookmark));
    }

    pub(crate) fn begin_note(&mut self, marked: Marked, removing: bool) {
        let Some(one) = self
            .session
            .bookmarks()
            .iter()
            .find(|one| one.marked == marked)
        else {
            return;
        };
        if removing && one.annotation.is_none() {
            self.remove_bookmark(marked);
            return;
        }
        self.bookmarking.draft = Some(NoteDraft {
            marked,
            removing,
            text: one.annotation.unwrap_or_default().to_owned(),
            error: None,
            focus: true,
        });
    }

    pub(crate) fn note_draft(&mut self) -> Option<&mut NoteDraft> {
        self.bookmarking.draft.as_mut()
    }

    pub(crate) fn changed_draft(&self) -> bool {
        self.bookmarking.draft.as_ref().is_some_and(|draft| {
            !draft.removing
                && self
                    .session
                    .bookmarks()
                    .iter()
                    .find(|one| one.marked == draft.marked)
                    .is_none_or(|one| one.annotation.unwrap_or_default() != draft.text)
        })
    }

    pub(crate) fn finish_note(&mut self, apply: bool) {
        let changed = self.changed_draft();
        let Some(mut draft) = self.bookmarking.draft.take() else {
            return;
        };
        if !apply {
            return;
        }
        if draft.removing {
            self.remove_bookmark(draft.marked);
        } else if let Err(error) = self
            .session
            .bookmarks_mut()
            .annotate(draft.marked, &draft.text)
        {
            draft.error = Some(error);
            self.bookmarking.draft = Some(draft);
            return;
        }
        if changed || draft.removing {
            self.workspace.note_changed();
        }
    }

    /// Removes a bookmark of the list, also a stale one, with its note.
    pub fn remove_bookmark(&mut self, marked: Marked) {
        self.session.bookmarks_mut().remove(marked);
        self.bookmarking.notice = None;
    }

    /// The bookmarks of the open files, in the order of
    /// [`Bookmarks::iter`](crate::Bookmarks::iter). Those of a file that was
    /// closed are kept, but not listed. It looks at each of them, so call it
    /// only while the list is shown.
    pub fn listed_bookmarks(&self) -> Vec<ListedBookmark<'_>> {
        let is_open = |source| self.session.source(source).is_some();
        let listed = self.session.bookmarks().iter();
        listed.filter(|one| is_open(one.bookmark.source)).collect()
    }

    /// Whether a bookmark of an open file is listed, without listing them.
    pub fn has_listed_bookmarks(&self) -> bool {
        let is_open = |source| self.session.source(source).is_some();
        let mut listed = self.session.bookmarks().iter();
        listed.any(|one| is_open(one.bookmark.source))
    }

    /// What to say about the last thing done with bookmarks, once.
    pub fn take_bookmark_notice(&mut self) -> Option<BookmarkNotice> {
        self.bookmarking.notice.take()
    }

    /// The start of the line of a listed bookmark, or why it cannot be read.
    /// `None` until a task has read it, and for one that is not current.
    pub fn bookmark_text(&self, marked: Marked) -> Option<&Result<LineStart, String>> {
        self.bookmarking.texts.get(&marked)
    }

    /// Whether a task reads texts of bookmarks.
    pub fn is_reading_bookmarks(&self) -> bool {
        self.bookmarking.texts.is_waiting()
    }

    /// Reads the text of the bookmarks `shown`, in a task, as far as it is not
    /// there yet. `near` are those to keep. Call it in every frame with what
    /// the list shows.
    pub fn read_bookmarks(&mut self, shown: &[Marked], near: &[Marked]) {
        let readable = |marked: &&Marked| self.reader_for(marked.position()).is_some();
        let shown: Vec<Marked> = shown.iter().filter(readable).copied().collect();
        let Some(wanted) = self.bookmarking.texts.want(&shown, near) else {
            return;
        };
        let limit = self.config.search.text;
        let wanted: Vec<_> = wanted
            .into_iter()
            .filter_map(|marked| {
                let (reader, encoding) = self.reader_for(marked.position())?;
                Some((marked, reader, encoding))
            })
            .collect();
        let submitted = self.searches.submit(BOOKMARK_TEXTS, move |context| {
            let mut texts = Vec::with_capacity(wanted.len());
            for (marked, reader, encoding) in &wanted {
                if context.is_cancelled() {
                    return TaskOutcome::Cancelled;
                }
                let text = read_line_start(reader, *encoding, marked.position().offset, limit);
                texts.push((*marked, text.map_err(|error| error.to_string())));
            }
            TaskOutcome::Completed(SearchAnswer::Bookmarks(texts))
        });
        if submitted.is_err() {
            // Ask again in the next frame.
            self.take_bookmark_texts(Vec::new());
            self.signal.updated();
        }
    }

    pub(super) fn take_bookmark_texts(&mut self, texts: Vec<(Marked, Result<LineStart, String>)>) {
        self.bookmarking.texts.take(texts);
    }

    /// Goes to the bookmark that waits for its tab, if that is shown now.
    pub(super) fn go_to_waiting_bookmark(&mut self) {
        let Some((tab, bookmark)) = self.bookmarking.going_to else {
            return;
        };
        if self.session.active() != Some(tab) {
            self.bookmarking.going_to = None;
            return;
        }
        // Its rows come later.
        let Some(mut view) = self.view().filter(|view| view.tab == tab) else {
            return;
        };
        let is_current = view.rows.generation() == bookmark.generation;
        if is_current {
            view.reveal(bookmark.offset, bookmark.offset, bookmark.offset);
            self.bookmarking.last = Some(bookmark);
        } else {
            self.bookmarking.notice = Some(BookmarkNotice::Stale);
        }
        self.bookmarking.going_to = None;
    }

    /// The file to read a bookmark's line from: none if the bookmark is of
    /// another generation than the one that is open.
    pub(super) fn reader_for(
        &self,
        at: Bookmark,
    ) -> Option<(Arc<PositionedReader>, ResolvedEncoding)> {
        let now = self.sources.get(&at.source)?;
        let encoding = now.index.index(at.generation).ok()?.encoding();
        Some((Arc::clone(&now.reader), encoding))
    }
}

/// The number of the line that starts at `start`, if it is in view or kept and
/// its number is known.
fn line_of(view: &OpenView<'_>, start: ByteOffset) -> Option<u64> {
    let window = view.rows.window();
    let shown = window.iter().find_map(|slot| match slot {
        RowSlot::Read { row, line } if row.start() == start => *line,
        _ => None,
    });
    shown.or_else(|| view.rows.row(start)?.line())
}

/// The line that a step starts from: that of the bookmark the user went to
/// last, while its place is marked; the marked line if it is in view; the first
/// line in view, which itself counts as a next one.
fn line_to_step_from(view: &OpenView<'_>, last: Option<Bookmark>, way: Step) -> Option<u64> {
    let generation = view.rows.generation();
    let selection = view.selection();
    let caret = selection
        .filter(|selection| selection.generation() == generation)
        .map(|selection| selection.active());
    if let (Some(last), Some(caret)) = (last, caret)
        && (last.source, last.generation, last.offset) == (view.source.id(), generation, caret)
    {
        return Some(last.line);
    }
    let window = view.rows.window();
    let row = caret.and_then(|caret| view.rows.row_with(caret));
    let in_view = row.and_then(|marked| {
        window.iter().find_map(|slot| match slot {
            RowSlot::Read { row, line } if row.start() == marked.start() => Some(*line),
            _ => None,
        })
    });
    match in_view {
        Some(line) => line,
        None => view.rows.top().line.map(|top| match way {
            Step::Next => top.saturating_sub(1),
            Step::Previous => top,
        }),
    }
}

// Never derive Debug for the user's draft.
pub(crate) struct NoteDraft {
    pub(crate) marked: Marked,
    pub(crate) removing: bool,
    pub(crate) text: String,
    pub(crate) error: Option<BookmarkError>,
    pub(crate) focus: bool,
}
