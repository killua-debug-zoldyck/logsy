use std::error::Error;
use std::fmt;

use logsy_model::{ByteOffset, SourceId};
use logsy_parser::EventReadError;

use crate::MetricError;

/// What one source's metric extraction counted. Each record is counted in
/// exactly one of `samples`, `missing_values`, `invalid_values`,
/// `missing_timestamps`, `invalid_timestamps` and `unplaced_timestamps`
/// (the value is looked at first), so they add up to `records`;
/// `truncated` counts records of any kind that were read only in part.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MetricCounts {
    /// Records (logical events) read.
    pub records: u64,
    /// Records that became a sample.
    pub samples: u64,
    /// Records without a value. Missing is not zero: no sample is made.
    pub missing_values: u64,
    /// Records whose captured text is not a value of the metric's type
    /// (not a number, out of range, not finite).
    pub invalid_values: u64,
    /// Records with a value but no timestamp (the profile has no timestamp
    /// rule, or the record's first line does not match it).
    pub missing_timestamps: u64,
    /// Records with a value whose timestamp text is malformed.
    pub invalid_timestamps: u64,
    /// Records with a value whose timestamp could not be placed on the UTC
    /// timeline (no time zone, no reference year, out of range).
    pub unplaced_timestamps: u64,
    /// Records longer than the reader's read limit, read in their first
    /// bytes only.
    pub truncated: u64,
}

/// How one source's extraction ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MetricSourceOutcome {
    /// Every record was read.
    Extracted(MetricCounts),
    /// The token was cancelled; samples reported so far stand.
    Cancelled,
    /// The caller asked to stop.
    Stopped,
}

/// One source's result, reported whether it succeeded or failed.
#[derive(Debug)]
pub struct MetricSourceReport {
    /// The source.
    pub source: SourceId,
    /// What happened.
    pub result: Result<MetricSourceOutcome, MetricSourceError>,
}

/// Why extracting a metric from one source failed.
#[derive(Debug)]
#[non_exhaustive]
pub enum MetricSourceError {
    /// The metric does not apply to the source's profile (for example the
    /// profile has no such field, or it holds text).
    Metric(MetricError),
    /// Reading the source's events failed.
    Read(EventReadError),
    /// A value could not be mapped back to source bytes. This is a defect in
    /// Logsy, reported rather than hidden.
    UnmappedValue {
        /// Where the event starts.
        event_start: ByteOffset,
    },
}

impl fmt::Display for MetricSourceError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Metric(error) => fmt::Display::fmt(error, formatter),
            Self::Read(error) => fmt::Display::fmt(error, formatter),
            Self::UnmappedValue { event_start } => write!(
                formatter,
                "a metric value in the event at byte {} could not be mapped back to the source; \
                 please report this as a Logsy bug",
                event_start.get()
            ),
        }
    }
}

impl Error for MetricSourceError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Metric(error) => Some(error),
            Self::Read(error) => Some(error),
            Self::UnmappedValue { .. } => None,
        }
    }
}
