use std::error::Error;
use std::fmt;

use logsy_model::{FileGeneration, SourceId};

/// Why a view could not be paused at a position. The view is unchanged.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum FollowViewError {
    /// The position is in another source.
    OtherSource {
        /// The position's source.
        given: SourceId,
        /// The view's source.
        expected: SourceId,
    },
    /// The position is in another file generation than the source's current
    /// one, so it names a line that is no longer there.
    StaleGeneration {
        /// The position's generation.
        given: FileGeneration,
        /// The source's current generation.
        current: FileGeneration,
    },
}

impl fmt::Display for FollowViewError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::OtherSource { given, expected } => write!(
                formatter,
                "the position is in source {}, not in source {}, which this view shows",
                given.get(),
                expected.get()
            ),
            Self::StaleGeneration { given, current } => write!(
                formatter,
                "the position is in file generation {} and the source is now on {}: the file was \
                 rotated, truncated or replaced",
                given.get(),
                current.get()
            ),
        }
    }
}

impl Error for FollowViewError {}
