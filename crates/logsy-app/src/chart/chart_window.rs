//! The buckets of a chart that are in view: zooming about one of them and
//! panning, never beyond the buckets there are.

use std::ops::Range;

/// The buckets in view, out of `total`: at least one while there are any,
/// at most all.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChartWindow {
    first: usize,
    len: usize,
    total: usize,
}

impl ChartWindow {
    /// All `total` buckets.
    pub fn whole(total: usize) -> Self {
        Self {
            first: 0,
            len: total,
            total,
        }
    }

    /// The buckets in view.
    pub fn range(&self) -> Range<usize> {
        self.first..self.first + self.len
    }

    /// The number of buckets there are.
    pub fn total(&self) -> usize {
        self.total
    }

    /// Whether every bucket is in view.
    pub fn is_whole(&self) -> bool {
        self.len == self.total
    }

    /// Shows half as many buckets, down to one, keeping `about` where it is
    /// in the view.
    pub fn zoom_in(&mut self, about: usize) {
        self.zoom(about, (self.len / 2).max(1));
    }

    /// Shows twice as many buckets, up to all, keeping `about` where it is in
    /// the view as far as the ends allow.
    pub fn zoom_out(&mut self, about: usize) {
        self.zoom(about, self.len.saturating_mul(2).min(self.total));
    }

    /// Moves the view `by` buckets, later if positive, stopping at both ends.
    pub fn pan(&mut self, by: isize) {
        let first = i128::try_from(self.first).unwrap_or(i128::MAX);
        self.place(first.saturating_add(by as i128));
    }

    /// Moves the view as little as needed to show bucket `index`.
    pub fn show(&mut self, index: usize) {
        let index = index.min(self.total.saturating_sub(1));
        if index < self.first {
            self.first = index;
        } else if index >= self.first + self.len {
            self.first = index + 1 - self.len;
        }
    }

    /// Shows `len` buckets with `about`, or the nearest bucket in view, at
    /// the same share of the view as before.
    fn zoom(&mut self, about: usize, len: usize) {
        if self.len == 0 {
            return;
        }
        let about = about.clamp(self.first, self.first + self.len - 1);
        // In u128, so that no product of two counts overflows.
        let offset = (about - self.first) as u128 * len as u128 / self.len as u128;
        self.len = len;
        let about = i128::try_from(about).unwrap_or(i128::MAX);
        self.place(about - i128::try_from(offset).unwrap_or(0));
    }

    /// Starts the view at `first`, or at the nearest bucket that keeps it
    /// inside.
    fn place(&mut self, first: i128) {
        let last_first = i128::try_from(self.total - self.len).unwrap_or(i128::MAX);
        let first = first.clamp(0, last_first);
        self.first = usize::try_from(first).unwrap_or(0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn window_zoom_keeps_the_cursor_and_stops_at_one_and_all() {
        let mut window = ChartWindow::whole(100);
        assert!(window.is_whole());
        // Bucket 75 is three quarters into the view, and stays there.
        window.zoom_in(75);
        assert_eq!(window.range(), 38..88);
        window.zoom_in(75);
        assert_eq!(window.range(), 57..82);
        for _ in 0..10 {
            window.zoom_in(75);
        }
        assert_eq!(window.range(), 75..76);
        // Out again, it stops at all.
        for _ in 0..10 {
            window.zoom_out(75);
        }
        assert_eq!(window.range(), 0..100);
        assert!(window.is_whole());
        // About a bucket outside the view: the nearest end of it.
        let mut window = ChartWindow::whole(100);
        window.zoom_in(0);
        assert_eq!(window.range(), 0..50);
        window.zoom_in(99);
        assert_eq!(window.range(), 25..50);
        // Nothing to zoom.
        let mut empty = ChartWindow::whole(0);
        empty.zoom_in(0);
        empty.zoom_out(3);
        assert_eq!(empty.range(), 0..0);
    }

    #[test]
    fn pan_stops_at_both_ends() {
        let mut window = ChartWindow::whole(10);
        window.zoom_in(0);
        assert_eq!(window.range(), 0..5);
        window.pan(-3);
        assert_eq!(window.range(), 0..5);
        window.pan(3);
        assert_eq!(window.range(), 3..8);
        window.pan(isize::MAX);
        assert_eq!(window.range(), 5..10);
        window.pan(isize::MIN);
        assert_eq!(window.range(), 0..5);
        window.show(7);
        assert_eq!(window.range(), 3..8);
        window.show(1);
        assert_eq!(window.range(), 1..6);
        window.show(usize::MAX);
        assert_eq!(window.range(), 5..10);
    }
}
