use std::error::Error;
use std::fmt;

use logsy_search::PatternError;

/// A named-capture pattern that cannot be used.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum CaptureError {
    /// The pattern does not compile within the limits, or asks for a line
    /// break.
    Pattern(PatternError),
    /// The pattern lacks the named capture group that holds the value.
    MissingCapture {
        /// The group name required.
        group: String,
    },
}

impl fmt::Display for CaptureError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Pattern(error) => fmt::Display::fmt(error, formatter),
            Self::MissingCapture { group } => write!(
                formatter,
                "the pattern has no capture group named `{group}`: wrap the text to extract in \
                 (?<{group}>...)"
            ),
        }
    }
}

impl Error for CaptureError {}
