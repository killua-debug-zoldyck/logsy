//! How the values of one series are distributed: a histogram of
//! its values in its time range and a heatmap of them per time bucket, in
//! the same bins, counted exactly.

use logsy_analytics::{ValueHeatmap, ValueHistogram};

/// The distribution of one series of the Metrics chart.
#[derive(Clone, Debug)]
pub struct SeriesDistribution {
    pub(crate) histogram: ValueHistogram,
    /// Why there is none, in words: more cells than the limit allows.
    pub(crate) heatmap: Result<ValueHeatmap, String>,
}

impl SeriesDistribution {
    /// How many of the values in the time range are in each value bin; it
    /// counts as many as the series' buckets.
    pub fn histogram(&self) -> &ValueHistogram {
        &self.histogram
    }

    /// How many of its values are in each time bucket of the series and
    /// each bin of the histogram; values outside the time range are counted
    /// apart. `Err` says why there is none.
    pub fn heatmap(&self) -> &Result<ValueHeatmap, String> {
        &self.heatmap
    }
}
