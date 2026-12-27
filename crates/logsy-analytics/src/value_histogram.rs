use crate::{BinPlacement, MetricSample, ValueBins};

/// Exact counts of metric values per value bin, with the values
/// below and above the bins counted apart, so every sample is accounted
/// for: the bins' counts, `below` and `above` add up to `total`.
#[derive(Clone, Debug, PartialEq)]
pub struct ValueHistogram {
    bins: ValueBins,
    counts: Vec<u64>,
    below: u64,
    above: u64,
}

impl ValueHistogram {
    /// An empty histogram over `bins`.
    pub fn new(bins: ValueBins) -> Self {
        Self {
            counts: vec![0; bins.len()],
            bins,
            below: 0,
            above: 0,
        }
    }

    /// Counts one sample's value.
    pub fn add(&mut self, sample: &MetricSample) {
        let count = match self.bins.place(sample.value) {
            BinPlacement::Below => &mut self.below,
            BinPlacement::Above => &mut self.above,
            BinPlacement::Bin(index) => match self.counts.get_mut(index) {
                Some(count) => count,
                None => &mut self.above,
            },
        };
        *count = count.saturating_add(1);
    }

    /// The bins.
    pub fn bins(&self) -> &ValueBins {
        &self.bins
    }

    /// The count of each bin, in value order.
    pub fn counts(&self) -> &[u64] {
        &self.counts
    }

    /// Values below the lower bound.
    pub fn below(&self) -> u64 {
        self.below
    }

    /// Values at or above the upper bound.
    pub fn above(&self) -> u64 {
        self.above
    }

    /// Every value counted.
    pub fn total(&self) -> u64 {
        self.counts
            .iter()
            .fold(self.below.saturating_add(self.above), |sum, count| {
                sum.saturating_add(*count)
            })
    }
}
