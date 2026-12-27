//! What a series draws per bucket: its values, their mean or a percentile.

use logsy_analytics::Quantile;

/// What the line of each series goes through. Statistics come from all the
/// values; only [`Values`](Self::Values) draws values themselves.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MetricLine {
    /// The values: in a bucket with many, its smallest and largest.
    #[default]
    Values,
    /// The mean of each bucket.
    Mean,
    /// The median of each bucket, estimated.
    P50,
    /// The 90th percentile of each bucket, estimated.
    P90,
    /// The 95th percentile of each bucket, estimated.
    P95,
    /// The 99th percentile of each bucket, estimated.
    P99,
}

impl MetricLine {
    /// Every choice, in the order of the screen.
    pub const ALL: [Self; 6] = [
        Self::Values,
        Self::Mean,
        Self::P50,
        Self::P90,
        Self::P95,
        Self::P99,
    ];

    /// The quantile of a percentile; `None` for the values and the mean.
    pub fn quantile(self) -> Option<Quantile> {
        let fraction = match self {
            Self::Values | Self::Mean => return None,
            Self::P50 => 0.5,
            Self::P90 => 0.9,
            Self::P95 => 0.95,
            Self::P99 => 0.99,
        };
        Quantile::new(fraction).ok()
    }

    /// Its name on screen.
    pub fn name(self) -> &'static str {
        match self {
            Self::Values => "Values",
            Self::Mean => "Mean",
            Self::P50 => "p50",
            Self::P90 => "p90",
            Self::P95 => "p95",
            Self::P99 => "p99",
        }
    }
}
