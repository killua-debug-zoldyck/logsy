use crate::BenchError;

/// The measured values of one metric, at least one and all finite.
#[derive(Clone, Debug, PartialEq)]
pub struct Measurements {
    sorted: Vec<f64>,
}

impl Measurements {
    /// The measurements `values`, in any order.
    ///
    /// # Errors
    ///
    /// Returns [`BenchError::InvalidWorkload`] if there are no values or one
    /// is not finite.
    pub fn new(mut values: Vec<f64>) -> Result<Self, BenchError> {
        if values.is_empty() || values.iter().any(|value| !value.is_finite()) {
            return Err(BenchError::invalid(
                "a metric needs at least one value, all finite",
            ));
        }
        values.sort_by(f64::total_cmp);
        Ok(Self { sorted: values })
    }

    /// How many values were measured.
    pub fn count(&self) -> usize {
        self.sorted.len()
    }

    /// The smallest value.
    pub fn min(&self) -> f64 {
        self.sorted[0]
    }

    /// The middle value, or the mean of the middle two.
    pub fn median(&self) -> f64 {
        let middle = self.sorted.len() / 2;
        if self.sorted.len().is_multiple_of(2) {
            f64::midpoint(self.sorted[middle - 1], self.sorted[middle])
        } else {
            self.sorted[middle]
        }
    }

    /// The 95th percentile by nearest rank: a measured value, never
    /// interpolated.
    pub fn p95(&self) -> f64 {
        let rank = (self.sorted.len() * 95).div_ceil(100);
        self.sorted[rank - 1]
    }

    /// The largest value.
    pub fn max(&self) -> f64 {
        self.sorted[self.sorted.len() - 1]
    }
}
