use std::ops::Range;

use crate::{Severity, SeverityRule};

/// What a [`SeverityRule`] found in one line.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum SeverityExtraction {
    /// A known level.
    Parsed(Severity),
    /// The pattern did not match: the line has no level.
    Missing,
    /// The pattern matched text that is not a known spelling of a level.
    Unrecognized {
        /// Where the captured text is in the line.
        span: Range<usize>,
    },
}

impl SeverityRule {
    /// Finds the severity in `text`, one physical line.
    pub fn extract(&self, text: &str) -> SeverityExtraction {
        self.extract_located(text).1
    }

    /// The same, with the place of the captured text also when it was read.
    pub(crate) fn extract_located(&self, text: &str) -> (Option<Range<usize>>, SeverityExtraction) {
        let Some(span) = self.pattern.capture(text) else {
            return (None, SeverityExtraction::Missing);
        };
        let read = match text.get(span.clone()).and_then(Severity::from_text) {
            Some(level) => SeverityExtraction::Parsed(level),
            None => SeverityExtraction::Unrecognized { span: span.clone() },
        };
        (Some(span), read)
    }
}
