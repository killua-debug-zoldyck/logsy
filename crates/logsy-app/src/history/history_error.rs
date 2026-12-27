use std::error::Error;
use std::fmt;

use logsy_model::SourceId;

/// Why a change to the session history was refused. It is unchanged.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum HistoryError {
    /// The source is not in the history.
    UnknownSource {
        /// The source.
        source: SourceId,
    },
    /// The source is in the history already.
    AlreadyListed {
        /// The source.
        source: SourceId,
    },
    /// The source to reopen is open.
    StillOpen {
        /// The source.
        source: SourceId,
    },
    /// The limit is outside its allowed range.
    InvalidLimit {
        /// The requested limit.
        requested: usize,
        /// The largest limit allowed; the smallest is 1.
        max: usize,
    },
}

impl fmt::Display for HistoryError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownSource { source } => {
                write!(formatter, "source {} is not in the history", source.get())
            }
            Self::AlreadyListed { source } => write!(
                formatter,
                "source {} is in the history already",
                source.get()
            ),
            Self::StillOpen { source } => write!(formatter, "source {} is open", source.get()),
            Self::InvalidLimit { requested, max } => write!(
                formatter,
                "invalid history limit of {requested}: it must be between 1 and {max}"
            ),
        }
    }
}

impl Error for HistoryError {}
