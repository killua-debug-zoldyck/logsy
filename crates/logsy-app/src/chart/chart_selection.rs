//! The bucket under a chart's cursor, and a stretch of buckets from an
//! anchor to it.

use std::ops::Range;

/// The cursor bucket, if one was chosen, and where a stretch started.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ChartSelection {
    cursor: Option<usize>,
    anchor: Option<usize>,
}

impl ChartSelection {
    /// The bucket under the cursor.
    pub fn cursor(&self) -> Option<usize> {
        self.cursor
    }

    /// The buckets from the anchor to the cursor, both in; the cursor's alone
    /// without an anchor.
    pub fn stretch(&self) -> Option<Range<usize>> {
        let cursor = self.cursor?;
        let anchor = self.anchor.unwrap_or(cursor);
        Some(cursor.min(anchor)..cursor.max(anchor) + 1)
    }

    /// Puts the cursor on `index` of `total` buckets, without a stretch.
    pub fn select(&mut self, index: usize, total: usize) {
        self.anchor = None;
        self.cursor = last(total).map(|last| index.min(last));
    }

    /// Moves the cursor `by` buckets, without a stretch. Without a cursor, it
    /// starts at the first bucket, or at the last when moving back.
    pub fn step(&mut self, by: isize, total: usize) {
        self.anchor = None;
        self.cursor = moved(self.cursor, by, total);
    }

    /// Moves the cursor `by` buckets, stretching from where it was.
    pub fn extend(&mut self, by: isize, total: usize) {
        self.keep_anchor(total);
        self.cursor = moved(self.cursor, by, total);
    }

    /// Moves the cursor to `index`, stretching from where it was.
    pub fn extend_to(&mut self, index: usize, total: usize) {
        self.keep_anchor(total);
        self.cursor = last(total).map(|last| index.min(last));
    }

    /// Anchors a stretch where the cursor is, unless one is anchored.
    fn keep_anchor(&mut self, total: usize) {
        let anchor = self.anchor.or(self.cursor);
        self.anchor = anchor.zip(last(total)).map(|(at, last)| at.min(last));
    }
}

/// The last of `total` buckets.
fn last(total: usize) -> Option<usize> {
    total.checked_sub(1)
}

/// `cursor` moved `by` buckets, inside `total`.
fn moved(cursor: Option<usize>, by: isize, total: usize) -> Option<usize> {
    let last = last(total)?;
    let Some(cursor) = cursor else {
        return Some(if by < 0 { last } else { 0 });
    };
    let cursor = cursor.min(last);
    Some(if by < 0 {
        cursor.saturating_sub(by.unsigned_abs())
    } else {
        cursor.saturating_add(by.unsigned_abs()).min(last)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selection_follows_the_arrows_and_stays_inside() {
        let mut selection = ChartSelection::default();
        assert_eq!(selection.stretch(), None);
        selection.step(1, 5);
        assert_eq!(selection.cursor(), Some(0));
        selection.step(1, 5);
        assert_eq!(selection.stretch(), Some(1..2));
        selection.step(-5, 5);
        assert_eq!(selection.cursor(), Some(0));
        selection.step(isize::MAX, 5);
        assert_eq!(selection.cursor(), Some(4));
        // Back from the end, then a stretch of three.
        let mut selection = ChartSelection::default();
        selection.step(-1, 5);
        assert_eq!(selection.cursor(), Some(4));
        selection.extend(-2, 5);
        assert_eq!(selection.stretch(), Some(2..5));
        selection.extend(isize::MIN, 5);
        assert_eq!(selection.stretch(), Some(0..5));
        // A step ends the stretch.
        selection.step(1, 5);
        assert_eq!(selection.stretch(), Some(1..2));
        // Dragging stretches from the click.
        selection.select(3, 5);
        selection.extend_to(1, 5);
        assert_eq!(selection.stretch(), Some(1..4));
        selection.extend_to(9, 5);
        assert_eq!(selection.stretch(), Some(3..5));
        // Fewer buckets than before: it is pulled inside.
        selection.step(0, 2);
        assert_eq!(selection.stretch(), Some(1..2));
        // None at all: nothing is selected.
        selection.select(0, 0);
        selection.step(1, 0);
        assert_eq!(selection.stretch(), None);
    }
}
