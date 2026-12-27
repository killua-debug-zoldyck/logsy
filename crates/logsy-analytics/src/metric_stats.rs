use std::cmp::Ordering;

use logsy_model::{ByteSpan, EventRef};
use logsy_parser::UtcTimestamp;

use crate::exact_sum::ExactSum;
use crate::metric_order::compare;
use crate::{MetricSample, MetricValue};

/// The sample that holds a minimum or maximum, with its exact source links.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MetricExtremum {
    /// The extreme value.
    pub value: MetricValue,
    /// When it happened.
    pub at: UtcTimestamp,
    /// The event it was read from.
    pub event: EventRef,
    /// The value's original bytes in the source.
    pub value_span: ByteSpan,
}

/// Exact statistics of a set of metric samples: count, minimum, maximum,
/// sum and mean. Integers are compared and summed exactly, also beside
/// floats, and the sum keeps every bit of every term until it is read.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MetricStats {
    count: u64,
    min: Option<MetricExtremum>,
    max: Option<MetricExtremum>,
    sum: ExactSum,
}

impl MetricStats {
    /// Adds one sample. On a tie, the extremes keep the earlier-added
    /// sample.
    pub fn add(&mut self, sample: &MetricSample) {
        self.count = self.count.saturating_add(1);
        let extremum = MetricExtremum {
            value: sample.value,
            at: sample.timestamp.instant(),
            event: sample.event,
            value_span: sample.value_span,
        };
        if self
            .min
            .is_none_or(|min| compare(sample.value, min.value) == Ordering::Less)
        {
            self.min = Some(extremum);
        }
        if self
            .max
            .is_none_or(|max| compare(sample.value, max.value) == Ordering::Greater)
        {
            self.max = Some(extremum);
        }
        match sample.value {
            MetricValue::Integer(value) => self.sum.add_integer(value),
            MetricValue::Float(value) => self.sum.add_float(value),
        }
    }

    /// The number of samples.
    pub fn count(&self) -> u64 {
        self.count
    }

    /// The smallest value and the first sample that had it, or `None`
    /// without samples.
    pub fn min(&self) -> Option<MetricExtremum> {
        self.min
    }

    /// The largest value and the first sample that had it, or `None`
    /// without samples.
    pub fn max(&self) -> Option<MetricExtremum> {
        self.max
    }

    /// The exact sum rounded once to the nearest `f64`; `Some(0.0)` without
    /// samples, and `None` if the sum is beyond the `f64` range.
    pub fn sum(&self) -> Option<f64> {
        self.sum.total()
    }

    /// [`sum`](Self::sum) divided by the count, or `None` without samples or
    /// beyond the `f64` range. When the sum's magnitude is below 2^53 (any
    /// integer metric whose values and count are not extreme) the sum is
    /// exact and the mean is the correctly rounded quotient.
    pub fn mean(&self) -> Option<f64> {
        if self.count == 0 {
            return None;
        }
        Some(self.sum()? / self.count as f64)
    }
}
