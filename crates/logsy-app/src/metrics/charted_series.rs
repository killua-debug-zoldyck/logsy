//! One metric as the chart has it: the statistics of every bucket from all
//! its values, the values to draw, what was not a value, and how the
//! values are distributed.

use logsy_analytics::{BucketSeries, DownsampledSeries, MetricCounts, MetricSpec};
use logsy_parser::Unit;

use super::SeriesDistribution;
use crate::FailedSource;

/// One series of the Metrics chart.
#[derive(Clone, Debug)]
pub struct ChartedSeries {
    pub(crate) name: String,
    /// What it was read with, so that its records can be found again.
    pub(crate) spec: MetricSpec,
    pub(crate) unit: Option<Unit>,
    pub(crate) summary: BucketSeries,
    pub(crate) points: DownsampledSeries,
    pub(crate) counts: MetricCounts,
    pub(crate) not_applied: Vec<FailedSource>,
    /// `None` unless it was asked for; why there is none in words.
    pub(crate) distribution: Option<Result<SeriesDistribution, String>>,
}

impl ChartedSeries {
    /// The metric's name.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The unit of its values, the same in every source read.
    pub fn unit(&self) -> Option<Unit> {
        self.unit
    }

    /// The exact statistics and percentile estimates of every bucket, from
    /// all the values.
    pub fn summary(&self) -> &BucketSeries {
        &self.summary
    }

    /// The values that are drawn: the smallest and largest of each bucket,
    /// with their records.
    pub fn points(&self) -> &DownsampledSeries {
        &self.points
    }

    /// Whether fewer values are drawn than there are in the range.
    pub fn is_downsampled(&self) -> bool {
        let drawn = u64::try_from(self.points.points().len()).unwrap_or(u64::MAX);
        drawn < self.summary.total_count()
    }

    /// The records read and what became of them, over the sources read.
    pub fn counts(&self) -> MetricCounts {
        self.counts
    }

    /// The sources this metric does not apply to, with why: no such field,
    /// one of text, or another type or unit. Their values are not in it.
    pub fn not_applied(&self) -> &[FailedSource] {
        &self.not_applied
    }

    /// How its values in the time range are distributed, once a shape that
    /// needs it was asked for: `None` before, and why there is none
    /// in words, such as when it has no values.
    pub fn distribution(&self) -> Option<&Result<SeriesDistribution, String>> {
        self.distribution.as_ref()
    }
}
