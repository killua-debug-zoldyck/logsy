use std::error::Error;
use std::fmt;
use std::path::PathBuf;

use crate::{MAX_TABS_CEILING, OrchestratorError};

/// Why the session refused a request. It is unchanged.
#[derive(Debug)]
#[non_exhaustive]
pub enum SessionError {
    /// As many tabs are open as allowed.
    TooManyTabs {
        /// The most tabs.
        max: usize,
    },
    /// The path cannot name a file.
    InvalidPath {
        /// The path as it was given.
        path: PathBuf,
        /// What Windows says about it.
        reason: String,
    },
    /// A saved investigation can be restored only while no tab is open.
    NotEmpty,
    /// The limit is outside its allowed range.
    InvalidTabLimit {
        /// The requested limit.
        requested: usize,
    },
    /// The worker threads did not start.
    Workers(OrchestratorError),
}

impl fmt::Display for SessionError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooManyTabs { max } => write!(
                formatter,
                "at most {max} tabs can be open: close one to open another"
            ),
            Self::InvalidPath { path, reason } => {
                write!(formatter, "{:?} is not a path: {reason}", path.display())
            }
            Self::NotEmpty => formatter.write_str(
                "an investigation can be restored only while no tab is open: close them first",
            ),
            Self::InvalidTabLimit { requested } => write!(
                formatter,
                "invalid limit of {requested} tabs: it must be between 1 and {MAX_TABS_CEILING}"
            ),
            Self::Workers(error) => error.fmt(formatter),
        }
    }
}

impl Error for SessionError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Workers(error) => Some(error),
            _ => None,
        }
    }
}
