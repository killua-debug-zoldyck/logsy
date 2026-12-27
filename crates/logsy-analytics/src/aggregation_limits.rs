use std::time::Duration;

use crate::AggregationError;

/// Default maximum number of time buckets in one aggregation: about one per
/// pixel of a 4K chart. Provisional until benchmarked.
pub const DEFAULT_MAX_BUCKETS: usize = 4_096;
/// Highest accepted maximum bucket count.
pub const MAX_BUCKETS_CEILING: usize = 1_000_000;

/// Default relative accuracy of quantile estimates: within ±1% of the
/// exact value. Provisional until benchmarked.
pub const DEFAULT_RELATIVE_ACCURACY: f64 = 0.01;
/// Finest accepted relative accuracy.
pub const MIN_RELATIVE_ACCURACY: f64 = 0.0001;
/// Coarsest accepted relative accuracy.
pub const MAX_RELATIVE_ACCURACY: f64 = 0.1;

/// Default number of bins each quantile sketch keeps for positive values
/// and as many for negative values: at the default accuracy they cover
/// values within a factor of about 7.8 × 10^8 of each other (γ^1024).
/// Provisional until benchmarked.
pub const DEFAULT_MAX_SKETCH_BINS: usize = 1_024;
/// Fewest accepted sketch bins.
pub const MIN_SKETCH_BINS: usize = 16;
/// Most accepted sketch bins.
pub const MAX_SKETCH_BINS_CEILING: usize = 65_536;

/// Narrowest accepted time bucket.
pub const MIN_BUCKET_WIDTH: Duration = Duration::from_millis(1);
/// Widest accepted time bucket: a leap year.
pub const MAX_BUCKET_WIDTH: Duration = Duration::from_secs(366 * 86_400);

/// Validated resource limits of one aggregation.
///
/// Memory is bounded by them: each bucket keeps exact statistics (a few
/// dozen bytes plus at most about 40 partial sums) and a quantile sketch
/// of at most `2 × max_sketch_bins` counters of 8 bytes. With the defaults
/// the worst case is about 4,096 × 2 × 1,024 × 8 B ≈ 67 MB, reached only if
/// every bucket's values span the sketch's whole range in both signs;
/// a sketch only grows to the range its values span. All three defaults are **provisional until benchmarked**.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AggregationLimits {
    max_buckets: usize,
    relative_accuracy: f64,
    max_sketch_bins: usize,
}

impl AggregationLimits {
    /// Limits allowing `max_buckets` buckets, quantile estimates within
    /// `relative_accuracy` (a fraction, such as `0.01`) of the exact value,
    /// and `max_sketch_bins` sketch bins per sign.
    ///
    /// # Errors
    ///
    /// Returns [`AggregationError::InvalidLimit`] if `max_buckets` is
    /// outside `1..=MAX_BUCKETS_CEILING`, `relative_accuracy` outside
    /// `MIN_RELATIVE_ACCURACY..=MAX_RELATIVE_ACCURACY` (or not a number), or
    /// `max_sketch_bins` outside `MIN_SKETCH_BINS..=MAX_SKETCH_BINS_CEILING`.
    pub fn new(
        max_buckets: usize,
        relative_accuracy: f64,
        max_sketch_bins: usize,
    ) -> Result<Self, AggregationError> {
        if !(1..=MAX_BUCKETS_CEILING).contains(&max_buckets) {
            return Err(AggregationError::InvalidLimit {
                limit: "maximum bucket count",
                value: max_buckets.to_string(),
                range: format!("1 to {MAX_BUCKETS_CEILING}"),
            });
        }
        if !(MIN_RELATIVE_ACCURACY..=MAX_RELATIVE_ACCURACY).contains(&relative_accuracy) {
            return Err(AggregationError::InvalidLimit {
                limit: "quantile relative accuracy",
                value: relative_accuracy.to_string(),
                range: format!("{MIN_RELATIVE_ACCURACY} to {MAX_RELATIVE_ACCURACY}"),
            });
        }
        if !(MIN_SKETCH_BINS..=MAX_SKETCH_BINS_CEILING).contains(&max_sketch_bins) {
            return Err(AggregationError::InvalidLimit {
                limit: "quantile sketch bins",
                value: max_sketch_bins.to_string(),
                range: format!("{MIN_SKETCH_BINS} to {MAX_SKETCH_BINS_CEILING}"),
            });
        }
        Ok(Self {
            max_buckets,
            relative_accuracy,
            max_sketch_bins,
        })
    }

    /// The most buckets one aggregation may have.
    pub fn max_buckets(&self) -> usize {
        self.max_buckets
    }

    /// The relative accuracy of quantile estimates.
    pub fn relative_accuracy(&self) -> f64 {
        self.relative_accuracy
    }

    /// The bins a quantile sketch keeps per sign.
    pub fn max_sketch_bins(&self) -> usize {
        self.max_sketch_bins
    }
}

impl Default for AggregationLimits {
    fn default() -> Self {
        Self {
            max_buckets: DEFAULT_MAX_BUCKETS,
            relative_accuracy: DEFAULT_RELATIVE_ACCURACY,
            max_sketch_bins: DEFAULT_MAX_SKETCH_BINS,
        }
    }
}
