use crate::{TimelineError, UtcTimestamp};

/// A stretch of the UTC timeline: the start is in it and the end is not. It
/// is the time filter of a timeline, and what selecting part of a chart
/// yields.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct TimeRange {
    start: UtcTimestamp,
    end: UtcTimestamp,
}

impl TimeRange {
    /// From `start` up to, but not including, `end`.
    ///
    /// # Errors
    ///
    /// Returns [`TimelineError::EmptyTimeRange`] unless `start` is before
    /// `end`.
    pub fn new(start: UtcTimestamp, end: UtcTimestamp) -> Result<Self, TimelineError> {
        if start < end {
            Ok(Self { start, end })
        } else {
            Err(TimelineError::EmptyTimeRange { start, end })
        }
    }

    /// The first instant in the range.
    pub fn start(self) -> UtcTimestamp {
        self.start
    }

    /// The first instant after it.
    pub fn end(self) -> UtcTimestamp {
        self.end
    }

    /// Whether `time` is in the range.
    pub fn contains(self, time: UtcTimestamp) -> bool {
        self.start <= time && time < self.end
    }
}
