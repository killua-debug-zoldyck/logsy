//! Which chart is exported, and the state of it that a picture shows, so
//! that a picture is never written beside other numbers.

use std::ops::Range;
use std::sync::atomic::{AtomicU64, Ordering};

use crate::chart::{ChartSelection, ChartWindow};

/// A chart that can be exported.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExportedChart {
    /// The Events chart.
    Events,
    /// The Metrics chart, every series.
    Metrics,
}

/// One state of a chart: its reading and the buckets an export of it
/// holds. Two are equal only for the same numbers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChartStamp {
    pub(crate) chart: ExportedChart,
    pub(crate) revision: u64,
    pub(crate) buckets: Range<usize>,
}

impl ChartStamp {
    /// The buckets an export holds: those chosen, or else those in view.
    pub fn buckets(&self) -> Range<usize> {
        self.buckets.clone()
    }
}

/// The buckets an export holds: the stretch chosen, or else those in view.
pub(crate) fn exported_buckets(selection: &ChartSelection, window: &ChartWindow) -> Range<usize> {
    selection.stretch().unwrap_or_else(|| window.range())
}

/// A number for a new reading of a chart, never given before in this
/// process, so that a reading that replaces another is told apart from it
/// even in a new tab or after the tab was shown again.
pub(crate) fn next_revision() -> u64 {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    NEXT.fetch_add(1, Ordering::Relaxed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_stretch_chosen_or_else_the_buckets_in_view() {
        let mut window = ChartWindow::whole(10);
        window.zoom_in(0);
        let mut selection = ChartSelection::default();
        assert_eq!(exported_buckets(&selection, &window), 0..5);
        selection.select(2, 10);
        selection.extend_to(3, 10);
        assert_eq!(exported_buckets(&selection, &window), 2..4);
        assert_ne!(next_revision(), next_revision());
    }
}
