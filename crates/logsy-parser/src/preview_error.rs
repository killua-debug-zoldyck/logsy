use std::error::Error;
use std::fmt;

use logsy_model::{ByteOffset, FileGeneration};

use crate::{EventReadError, MAX_PREVIEW_RECORDS, ProfileError};

/// Why there is no preview.
#[derive(Debug)]
#[non_exhaustive]
pub enum PreviewError {
    /// The profile is not valid; the error names its key, line and column.
    Profile(ProfileError),
    /// Reading the source failed.
    Read(EventReadError),
    /// The chosen part is of another file generation than the source's
    /// current one.
    StaleGeneration {
        /// The generation given.
        given: FileGeneration,
        /// The source's current generation.
        current: FileGeneration,
    },
    /// A value could not be mapped back to source bytes. This is a defect in
    /// Logsy, reported rather than hidden.
    Unmapped {
        /// Where the event starts.
        event_start: ByteOffset,
    },
    /// The limit is outside `1..=MAX_PREVIEW_RECORDS`.
    InvalidLimit {
        /// The requested limit.
        requested: usize,
    },
}

impl fmt::Display for PreviewError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Profile(error) => error.fmt(formatter),
            Self::Read(error) => error.fmt(formatter),
            Self::StaleGeneration { given, current } => write!(
                formatter,
                "the chosen lines are of file generation {} and the source is now on {}: the file \
                 was rotated, truncated or replaced; choose them again",
                given.get(),
                current.get()
            ),
            Self::Unmapped { event_start } => write!(
                formatter,
                "a value in the event at byte {} could not be mapped back to the source; please \
                 report this as a Logsy bug",
                event_start.get()
            ),
            Self::InvalidLimit { requested } => write!(
                formatter,
                "invalid preview of {requested} records: it must be between 1 and \
                 {MAX_PREVIEW_RECORDS}"
            ),
        }
    }
}

impl Error for PreviewError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Profile(error) => Some(error),
            Self::Read(error) => Some(error),
            Self::StaleGeneration { .. } | Self::Unmapped { .. } | Self::InvalidLimit { .. } => {
                None
            }
        }
    }
}

impl From<ProfileError> for PreviewError {
    fn from(error: ProfileError) -> Self {
        Self::Profile(error)
    }
}

impl From<EventReadError> for PreviewError {
    fn from(error: EventReadError) -> Self {
        Self::Read(error)
    }
}
