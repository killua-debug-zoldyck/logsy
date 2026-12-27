use std::error::Error;
use std::fmt;
use std::time::Duration;

/// Why an aggregation could not be set up. Each message says how to fix it.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum AggregationError {
    /// A limit is outside its accepted range.
    InvalidLimit {
        /// Which limit.
        limit: &'static str,
        /// The value given.
        value: String,
        /// The accepted range.
        range: String,
    },
    /// The time range is empty: its end is not after its start.
    EmptyRange,
    /// The bucket width is outside the accepted range.
    WidthOutOfRange {
        /// The width given.
        width: Duration,
        /// The narrowest accepted width.
        min: Duration,
        /// The widest accepted width.
        max: Duration,
    },
    /// The range needs more buckets of this width than the limit allows.
    TooManyBuckets {
        /// Buckets the range needs.
        needed: u64,
        /// The limit.
        limit: usize,
    },
    /// A value range is empty, not finite, or too narrow for its bins'
    /// edges to differ.
    EmptyValueRange,
    /// A heatmap needs more cells than the limit allows.
    TooManyCells {
        /// Cells the heatmap needs (time buckets × value bins).
        needed: u64,
        /// The limit.
        limit: usize,
    },
    /// A quantile is not between 0 and 1.
    InvalidQuantile {
        /// The value given.
        value: f64,
    },
}

impl fmt::Display for AggregationError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidLimit {
                limit,
                value,
                range,
            } => write!(
                formatter,
                "the {limit} {value} is not accepted; use a value from {range}"
            ),
            Self::EmptyRange => {
                formatter.write_str("the time range is empty: choose an end after its start")
            }
            Self::WidthOutOfRange { width, min, max } => write!(
                formatter,
                "a bucket width of {width:?} is not accepted; use a width from {min:?} to {max:?}"
            ),
            Self::TooManyBuckets { needed, limit } => write!(
                formatter,
                "the range needs {needed} buckets, more than the limit of {limit}: choose wider \
                 buckets or a shorter range"
            ),
            Self::EmptyValueRange => formatter.write_str(
                "the value range is empty, not finite, or too narrow for its bins: choose a finite \
                 upper bound above the lower bound, or fewer bins",
            ),
            Self::TooManyCells { needed, limit } => write!(
                formatter,
                "the heatmap needs {needed} cells, more than the limit of {limit}: choose fewer \
                 time buckets or fewer value bins"
            ),
            Self::InvalidQuantile { value } => write!(
                formatter,
                "the quantile {value} is not between 0 and 1 (for example 0.95 for the 95th \
                 percentile)"
            ),
        }
    }
}

impl Error for AggregationError {}
