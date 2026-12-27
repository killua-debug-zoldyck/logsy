use std::ops::Range;

use crate::timestamp_reading::read_timestamp;
use crate::{ParsedTimestamp, TimestampError, TimestampRule};

/// What a [`TimestampRule`] found in one line. Problems are flagged, never
/// guessed at or dropped.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum TimestampExtraction {
    /// The timestamp was read.
    Parsed(ParsedTimestamp),
    /// The pattern did not match: the line has no timestamp.
    Missing,
    /// The pattern matched but the text is not a valid timestamp in the
    /// profile's format.
    Invalid {
        /// Where the captured text is in the line.
        span: Range<usize>,
        /// Why it could not be read; its positions are within the span.
        error: TimestampError,
    },
}

impl TimestampRule {
    /// Finds and reads the timestamp in `text`, one physical line.
    pub fn extract(&self, text: &str) -> TimestampExtraction {
        self.extract_located(text).1
    }

    /// The same, with the place of the captured text also when it was read.
    pub(crate) fn extract_located(
        &self,
        text: &str,
    ) -> (Option<Range<usize>>, TimestampExtraction) {
        let Some(span) = self.pattern.capture(text) else {
            return (None, TimestampExtraction::Missing);
        };
        let captured = text.get(span.clone()).unwrap_or_default();
        let read = match read_timestamp(&self.format, captured) {
            Ok(timestamp) => TimestampExtraction::Parsed(timestamp),
            Err(error) => TimestampExtraction::Invalid {
                span: span.clone(),
                error,
            },
        };
        (Some(span), read)
    }
}
