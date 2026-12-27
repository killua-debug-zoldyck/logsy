use std::fmt;

use crate::AggregationError;

/// The name of the quantile estimation method, for the chart's label.
pub const QUANTILE_METHOD: &str = "DDSketch";

/// A validated quantile: a fraction between 0 and 1, such as `0.95` for
/// the 95th percentile. The q-quantile of n values is the value of rank
/// ⌊q·(n−1)⌋ (from 0) in ascending order.
#[derive(Clone, Copy, Debug, PartialEq, PartialOrd)]
pub struct Quantile(f64);

impl Quantile {
    /// The quantile `value`.
    ///
    /// # Errors
    ///
    /// Returns [`AggregationError::InvalidQuantile`] unless `value` is in
    /// `0.0..=1.0`.
    pub fn new(value: f64) -> Result<Self, AggregationError> {
        if (0.0..=1.0).contains(&value) {
            Ok(Self(value))
        } else {
            Err(AggregationError::InvalidQuantile { value })
        }
    }

    /// The fraction.
    pub fn value(self) -> f64 {
        self.0
    }
}

/// What a chart must say about quantile estimates: the method and its
/// error bound. Rendering waits for the UI milestone; this is the data.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct QuantileLabel {
    /// The method, [`QUANTILE_METHOD`].
    pub method: &'static str,
    /// Every estimate is within this fraction of the exact quantile's
    /// magnitude, unless `lowest_collapsed`.
    pub relative_accuracy: f64,
    /// Whether the bucket's values spanned more than the sketch's bins, so
    /// its lowest magnitudes were merged: estimates of quantiles among them
    /// may exceed the bound (they are too large in magnitude); the others
    /// keep it.
    pub lowest_collapsed: bool,
}

impl fmt::Display for QuantileLabel {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "{} estimate, within ±{}% of the exact value",
            self.method,
            self.relative_accuracy * 100.0
        )?;
        if self.lowest_collapsed {
            formatter
                .write_str(" except for the lowest values, which exceeded the sketch's range")?;
        }
        Ok(())
    }
}
