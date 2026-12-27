use crate::AggregationError;

/// Default maximum number of value bins in a histogram or heatmap.
/// Provisional until benchmarked.
pub const DEFAULT_MAX_HISTOGRAM_BINS: usize = 1_000;
/// Highest accepted maximum number of value bins.
pub const MAX_HISTOGRAM_BINS_CEILING: usize = 100_000;

/// Default maximum number of heatmap cells (time buckets × value bins):
/// 8 MiB of counters. Provisional until benchmarked.
pub const DEFAULT_MAX_HEATMAP_CELLS: usize = 1_048_576;
/// Highest accepted maximum number of heatmap cells.
pub const MAX_HEATMAP_CELLS_CEILING: usize = 16_777_216;

/// Default maximum number of distinct values a top-occurrences count
/// tracks. Provisional until benchmarked.
pub const DEFAULT_MAX_DISTINCT_VALUES: usize = 10_000;
/// Highest accepted maximum number of distinct values.
pub const MAX_DISTINCT_VALUES_CEILING: usize = 1_000_000;

/// Default maximum length, in bytes, of a value a top-occurrences count
/// keeps. Provisional until benchmarked.
pub const DEFAULT_MAX_VALUE_LEN: usize = 1_024;
/// Highest accepted maximum value length.
pub const MAX_VALUE_LEN_CEILING: usize = 65_536;

/// Validated resource limits of histograms, heatmaps and top-occurrence
/// counts. A heatmap holds at most `max_heatmap_cells` counters of
/// 8 bytes (8 MiB by default); a top-occurrences count holds at most
/// `max_distinct_values` values of at most `max_value_len` bytes (about
/// 10 MiB of text by default, plus map overhead). All defaults are
/// **provisional until benchmarked**.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DistributionLimits {
    max_histogram_bins: usize,
    max_heatmap_cells: usize,
    max_distinct_values: usize,
    max_value_len: usize,
}

impl DistributionLimits {
    /// Limits with these maxima.
    ///
    /// # Errors
    ///
    /// Returns [`AggregationError::InvalidLimit`] for a value of zero or
    /// above its ceiling.
    pub fn new(
        max_histogram_bins: usize,
        max_heatmap_cells: usize,
        max_distinct_values: usize,
        max_value_len: usize,
    ) -> Result<Self, AggregationError> {
        check(
            "maximum value bin count",
            max_histogram_bins,
            MAX_HISTOGRAM_BINS_CEILING,
        )?;
        check(
            "maximum heatmap cell count",
            max_heatmap_cells,
            MAX_HEATMAP_CELLS_CEILING,
        )?;
        check(
            "maximum distinct value count",
            max_distinct_values,
            MAX_DISTINCT_VALUES_CEILING,
        )?;
        check("maximum value length", max_value_len, MAX_VALUE_LEN_CEILING)?;
        Ok(Self {
            max_histogram_bins,
            max_heatmap_cells,
            max_distinct_values,
            max_value_len,
        })
    }

    /// The most value bins of a histogram or heatmap.
    pub fn max_histogram_bins(&self) -> usize {
        self.max_histogram_bins
    }

    /// The most cells of a heatmap.
    pub fn max_heatmap_cells(&self) -> usize {
        self.max_heatmap_cells
    }

    /// The most distinct values a top-occurrences count tracks.
    pub fn max_distinct_values(&self) -> usize {
        self.max_distinct_values
    }

    /// The longest value, in bytes, a top-occurrences count keeps.
    pub fn max_value_len(&self) -> usize {
        self.max_value_len
    }
}

impl Default for DistributionLimits {
    fn default() -> Self {
        Self {
            max_histogram_bins: DEFAULT_MAX_HISTOGRAM_BINS,
            max_heatmap_cells: DEFAULT_MAX_HEATMAP_CELLS,
            max_distinct_values: DEFAULT_MAX_DISTINCT_VALUES,
            max_value_len: DEFAULT_MAX_VALUE_LEN,
        }
    }
}

fn check(limit: &'static str, value: usize, ceiling: usize) -> Result<(), AggregationError> {
    if (1..=ceiling).contains(&value) {
        Ok(())
    } else {
        Err(AggregationError::InvalidLimit {
            limit,
            value: value.to_string(),
            range: format!("1 to {ceiling}"),
        })
    }
}
