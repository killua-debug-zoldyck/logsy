use std::cmp::Ordering;

use crate::metric_order::compare;
use crate::{AggregationError, DistributionLimits, MetricValue};

/// Where a value falls relative to [`ValueBins`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BinPlacement {
    /// Below the lower bound.
    Below,
    /// In the bin of this index.
    Bin(usize),
    /// At or above the upper bound.
    Above,
}

/// A validated division of the value range `[lower, upper)` into `len`
/// half-open bins of equal width. Bin `i` runs from edge `i` to
/// edge `i + 1`, where edge `i` is `lower + (upper − lower) · i / len`
/// computed in `f64` and the last edge is exactly `upper`. Values,
/// integers included, are compared with the edges exactly, so a value is
/// always in the bin whose edges contain it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ValueBins {
    lower: f64,
    upper: f64,
    len: usize,
}

impl ValueBins {
    /// `count` bins covering `[lower, upper)`.
    ///
    /// # Errors
    ///
    /// Returns [`AggregationError::EmptyValueRange`] unless both bounds are
    /// finite, `lower < upper` and every edge differs from the next, and
    /// [`AggregationError::InvalidLimit`] for a `count` of zero or above
    /// the limit.
    pub fn new(
        lower: f64,
        upper: f64,
        count: usize,
        limits: &DistributionLimits,
    ) -> Result<Self, AggregationError> {
        let limit = limits.max_histogram_bins();
        if !(1..=limit).contains(&count) {
            return Err(AggregationError::InvalidLimit {
                limit: "value bin count",
                value: count.to_string(),
                range: format!("1 to {limit}"),
            });
        }
        if !(lower.is_finite() && upper.is_finite() && lower < upper && (upper - lower).is_finite())
        {
            return Err(AggregationError::EmptyValueRange);
        }
        let bins = Self {
            lower,
            upper,
            len: count,
        };
        if (0..count).any(|index| bins.edge(index) >= bins.edge(index + 1)) {
            return Err(AggregationError::EmptyValueRange);
        }
        Ok(bins)
    }

    /// The number of bins.
    pub fn len(&self) -> usize {
        self.len
    }

    /// Whether there are no bins; never true for validated bins.
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// The lower (included) and upper (excluded) edge of bin `index`, or
    /// `None` past the last bin.
    pub fn range(&self, index: usize) -> Option<(f64, f64)> {
        (index < self.len).then(|| (self.edge(index), self.edge(index + 1)))
    }

    /// Where `value` falls.
    pub fn place(&self, value: MetricValue) -> BinPlacement {
        if compare(value, MetricValue::Float(self.lower)) == Ordering::Less {
            return BinPlacement::Below;
        }
        if compare(value, MetricValue::Float(self.upper)) != Ordering::Less {
            return BinPlacement::Above;
        }
        let as_float = match value {
            MetricValue::Integer(value) => value as f64,
            MetricValue::Float(value) => value,
        };
        let guess = (as_float - self.lower) / (self.upper - self.lower) * self.len as f64;
        // A guess near the true bin; the exact comparisons below settle it.
        let mut index = (guess.max(0.0) as usize).min(self.len - 1);
        while index > 0 && compare(value, MetricValue::Float(self.edge(index))) == Ordering::Less {
            index -= 1;
        }
        while index + 1 < self.len
            && compare(value, MetricValue::Float(self.edge(index + 1))) != Ordering::Less
        {
            index += 1;
        }
        BinPlacement::Bin(index)
    }

    fn edge(&self, index: usize) -> f64 {
        if index >= self.len {
            return self.upper;
        }
        self.lower + (self.upper - self.lower) * index as f64 / self.len as f64
    }
}
