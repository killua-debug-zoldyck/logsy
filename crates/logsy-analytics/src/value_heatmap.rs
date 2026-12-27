use crate::{
    AggregationError, BinPlacement, DistributionLimits, MetricSample, TimeBuckets, ValueBins,
};

/// Exact counts of metric samples per time bucket and value bin:
/// a heatmap's cells. Each time bucket also counts the values below and
/// above the bins, and samples outside the time range are counted apart,
/// so every sample is accounted for.
#[derive(Clone, Debug, PartialEq)]
pub struct ValueHeatmap {
    time: TimeBuckets,
    values: ValueBins,
    /// Row-major: one row of `values.len() + 2` counters per time bucket,
    /// the bins then below and above.
    cells: Vec<u64>,
    outside_time_range: u64,
    total: u64,
}

impl ValueHeatmap {
    /// An empty heatmap over `time` buckets and `values` bins.
    ///
    /// # Errors
    ///
    /// Returns [`AggregationError::TooManyCells`] if time buckets × value
    /// bins exceeds the limit.
    pub fn new(
        time: TimeBuckets,
        values: ValueBins,
        limits: &DistributionLimits,
    ) -> Result<Self, AggregationError> {
        let needed = (time.len() as u64).saturating_mul(values.len() as u64);
        let limit = limits.max_heatmap_cells();
        if needed > limit as u64 {
            return Err(AggregationError::TooManyCells { needed, limit });
        }
        Ok(Self {
            cells: vec![0; time.len() * (values.len() + 2)],
            time,
            values,
            outside_time_range: 0,
            total: 0,
        })
    }

    /// Counts one sample in its cell.
    pub fn add(&mut self, sample: &MetricSample) {
        self.total = self.total.saturating_add(1);
        let Some(row) = self.time.index_of(sample.timestamp.instant()) else {
            self.outside_time_range = self.outside_time_range.saturating_add(1);
            return;
        };
        let column = match self.values.place(sample.value) {
            BinPlacement::Bin(index) => index,
            BinPlacement::Below => self.values.len(),
            BinPlacement::Above => self.values.len() + 1,
        };
        let width = self.values.len() + 2;
        if let Some(cell) = self.cells.get_mut(row * width + column) {
            *cell = cell.saturating_add(1);
        }
    }

    /// The time buckets (rows).
    pub fn time_buckets(&self) -> &TimeBuckets {
        &self.time
    }

    /// The value bins (columns).
    pub fn value_bins(&self) -> &ValueBins {
        &self.values
    }

    /// Samples in time bucket `row` and value bin `column`, or `None`
    /// outside the grid.
    pub fn count(&self, row: usize, column: usize) -> Option<u64> {
        (column < self.values.len())
            .then(|| self.cell(row, column))
            .flatten()
    }

    /// Samples in time bucket `row` below the value bins.
    pub fn below(&self, row: usize) -> Option<u64> {
        self.cell(row, self.values.len())
    }

    /// Samples in time bucket `row` at or above the value bins' upper
    /// bound.
    pub fn above(&self, row: usize) -> Option<u64> {
        self.cell(row, self.values.len() + 1)
    }

    /// Samples whose time was outside the time buckets' range.
    pub fn outside_time_range(&self) -> u64 {
        self.outside_time_range
    }

    /// Every sample counted.
    pub fn total(&self) -> u64 {
        self.total
    }

    fn cell(&self, row: usize, column: usize) -> Option<u64> {
        if row >= self.time.len() {
            return None;
        }
        self.cells
            .get(row * (self.values.len() + 2) + column)
            .copied()
    }
}
