use logsy_model::ByteOffset;

use crate::{CaretMove, OpenView, Selection, moved_caret};

/// Selecting text in the tab that is shown. Places are source bytes of the file
/// generation that the rows show.
impl OpenView<'_> {
    /// What is selected. It can be of an older file generation.
    pub fn selection(&self) -> Option<Selection> {
        *self.selection
    }

    /// Selects from `anchor` to `active`, brings the line that starts at
    /// `line` into view and stays there: how a match, a bookmark and a row of
    /// the timeline are shown.
    pub(super) fn reveal(&mut self, anchor: ByteOffset, active: ByteOffset, line: ByteOffset) {
        self.select(anchor, active);
        self.rows.bring_into_view(line);
        self.pause();
    }

    /// Selects from `anchor` to `active`; nothing, but a place, if they are
    /// equal.
    pub fn select(&mut self, anchor: ByteOffset, active: ByteOffset) {
        let generation = self.rows.generation();
        let source = self.source.id();
        *self.selection = Some(Selection::new(source, generation, anchor, active));
        if anchor != active {
            self.pause();
        }
    }

    /// Selects from where the selection began to `active`. The rows stay
    /// where they are from now on, so that the user sees what is selected.
    pub fn extend_selection(&mut self, active: ByteOffset) {
        let anchor = self
            .current()
            .map_or(active, |selection| selection.anchor());
        self.select(anchor, active);
    }

    /// Extends the selection by a move of the keyboard, from the first line in
    /// the window if there is none, and brings its active end into view.
    pub fn extend_by(&mut self, caret_move: CaretMove) {
        let top = self.rows.top().offset;
        let anchor = self.current().map_or(top, |selection| selection.anchor());
        let to = self.place_after(caret_move);
        self.select(anchor, to);
        self.rows.bring_into_view(to);
    }

    /// Moves the marked place by a move of the keyboard, from the first line in
    /// the window if there is none, and brings it into view. Nothing is
    /// selected then.
    pub fn move_place(&mut self, caret_move: CaretMove) {
        let to = self.place_after(caret_move);
        self.select(to, to);
        self.pause();
        self.rows.bring_into_view(to);
    }

    fn place_after(&self, caret_move: CaretMove) -> ByteOffset {
        let top = self.rows.top().offset;
        let from = self.current().map_or(top, |selection| selection.active());
        // The line of the active end is not read: go there first.
        moved_caret(self.rows, from, caret_move).unwrap_or(from)
    }

    /// Selects everything that the file holds now.
    pub fn select_all(&mut self) {
        let (start, end) = (self.rows.content_start(), self.rows.source_end());
        *self.selection = Some(Selection::new(
            self.source.id(),
            self.rows.generation(),
            start,
            end,
        ));
    }

    /// Selects nothing.
    pub fn clear_selection(&mut self) {
        *self.selection = None;
    }

    /// Scrolls while the mouse selects past the edge of the view.
    pub fn scroll_while_selecting(&mut self, rows: i64) {
        self.rows.scroll_rows(rows);
        self.pause();
    }

    /// The selection, if it is of the file that is shown.
    fn current(&self) -> Option<Selection> {
        self.selection()
            .filter(|selection| selection.generation() == self.rows.generation())
    }
}
