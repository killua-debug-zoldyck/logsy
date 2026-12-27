use crate::{
    ActiveSearch, Bookmarks, FollowView, Highlights, LinePosition, RowView, Selection,
    SessionSource, SourceNow, TabId,
};

/// The tab that is shown, if its source is open and is being followed.
pub struct OpenView<'a> {
    /// The tab.
    pub tab: TabId,
    /// Its source.
    pub source: &'a SessionSource,
    /// The state of the source.
    pub now: &'a SourceNow,
    /// Its rows, to draw and to scroll.
    pub rows: &'a mut RowView,
    /// Whether it follows the newest line or is paused, and where.
    pub follow: &'a mut FollowView,
    /// What is selected in it.
    pub(super) selection: &'a mut Option<Selection>,
    /// The bookmarks of every file.
    pub bookmarks: &'a Bookmarks,
    /// The search, if it is of the file that is shown.
    pub search: Option<&'a mut ActiveSearch>,
    /// The user's highlight rules, if any.
    pub highlights: Option<&'a mut Highlights>,
    /// Why something could not be read, if so.
    pub problem: Option<&'a str>,
}

impl OpenView<'_> {
    /// Stays at the rows that are shown while the file grows.
    pub fn pause(&mut self) {
        // Refused only for a place in another generation, and the rows are
        // of the one that is shown.
        let _ = self.follow.pause_at(self.place());
    }

    /// Goes to the newest line and stays with it.
    pub fn resume(&mut self) {
        self.follow.resume();
        self.rows.follow_end();
    }

    /// The user moved the rows by hand. Moving up pauses. Moving down resumes
    /// once the last line is in view, which can be later, when its rows are
    /// read.
    pub fn moved(&mut self, towards_end: bool) {
        if !towards_end {
            self.pause();
        }
        self.keep_up();
    }

    /// Goes to the newest line if the view follows it, or if the user has
    /// moved there; otherwise keeps the place in step with the rows.
    pub(super) fn keep_up(&mut self) {
        if self.follow.is_following() || self.rows.take_reached_end() {
            self.resume();
        } else {
            self.keep_place();
        }
    }

    /// Keeps the place of a paused view in step with its rows, whose line
    /// number can become known later. A stale place is left alone: it says
    /// where the user was in the old file.
    fn keep_place(&mut self) {
        let is_stale = self.follow.anchor().is_some_and(|at| at.stale.is_some());
        if !is_stale && self.place().is_some() {
            self.pause();
        }
    }

    /// Whether the current match of the search is in a part of its line that is
    /// not shown, because the line is too long.
    pub fn hides_current_match(&self) -> bool {
        let current = self.search.as_ref().and_then(|search| search.current());
        let hidden = current.and_then(|found| {
            let row = self.rows.row(found.line.start())?;
            let end = row.source_offset(row.text().len())?;
            Some(row.is_cut_off() && found.matched.end() > end)
        });
        hidden.unwrap_or(false)
    }

    /// The first row, if its line number is known.
    fn place(&self) -> Option<LinePosition> {
        let top = self.rows.top();
        Some(LinePosition {
            source: self.source.id(),
            generation: self.rows.generation(),
            line: top.line.filter(|_| self.now.line_count > 0)?,
            offset: top.offset,
        })
    }
}
