use std::error::Error;
use std::fmt;

use logsy_model::SourceId;

use crate::{MAX_TIMELINE_CAP, MAX_TIMELINE_SOURCES, UtcTimestamp};

/// Why a timeline, or part of its settings, was refused. A source that fails
/// to read is not such an error; it is reported with the timeline.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum TimelineError {
    /// There are more sources than one timeline reads side by side.
    TooManySources {
        /// The number of sources.
        count: usize,
    },
    /// The same source is given twice, so its events would be shown twice.
    RepeatedSource {
        /// The source.
        source: SourceId,
    },
    /// The cap is outside `1..=MAX_TIMELINE_CAP`.
    InvalidCap {
        /// The requested cap.
        requested: usize,
    },
    /// A time range does not end after it starts.
    EmptyTimeRange {
        /// The start given.
        start: UtcTimestamp,
        /// The end given.
        end: UtcTimestamp,
    },
}

impl fmt::Display for TimelineError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooManySources { count } => write!(
                formatter,
                "a timeline of {count} sources was asked for, and at most {MAX_TIMELINE_SOURCES} \
                 can be read together: choose fewer sources"
            ),
            Self::RepeatedSource { source } => write!(
                formatter,
                "source {} is in the timeline more than once",
                source.get()
            ),
            Self::InvalidCap { requested } => write!(
                formatter,
                "invalid timeline cap of {requested} events: it must be between 1 and \
                 {MAX_TIMELINE_CAP}"
            ),
            Self::EmptyTimeRange { start, end } => write!(
                formatter,
                "the time range from {start} to {end} is empty: its end must be after its start"
            ),
        }
    }
}

impl Error for TimelineError {}
