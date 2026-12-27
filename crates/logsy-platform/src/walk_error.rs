use std::error::Error;
use std::fmt;
use std::io;
use std::path::PathBuf;

use crate::OpenFailure;

/// Why a folder walk could not start.
#[derive(Debug)]
#[non_exhaustive]
pub enum WalkError {
    /// A file mask is not valid.
    InvalidMask {
        /// The mask as given.
        mask: String,
        /// What is wrong with it.
        reason: &'static str,
    },
    /// The file limit is outside its allowed range.
    InvalidMaxFiles {
        /// The requested limit.
        requested: usize,
        /// The largest limit allowed; the smallest is 1.
        max: usize,
    },
    /// The folder to walk cannot be listed.
    Root {
        /// The folder.
        path: PathBuf,
        /// Why, in terms the user can act on.
        reason: OpenFailure,
        /// The operating system error.
        source: io::Error,
    },
    /// The path to walk is not a folder.
    NotAFolder {
        /// The path.
        path: PathBuf,
    },
}

impl fmt::Display for WalkError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidMask { mask, reason } => {
                write!(formatter, "invalid file mask {mask:?}: {reason}")
            }
            Self::InvalidMaxFiles { requested, max } => write!(
                formatter,
                "invalid file limit of {requested}: it must be between 1 and {max}"
            ),
            Self::Root {
                path,
                reason,
                source,
            } => write!(
                formatter,
                "cannot list the folder {}: {} ({source})",
                path.display(),
                reason.folder_hint()
            ),
            Self::NotAFolder { path } => write!(
                formatter,
                "{} is not a folder; choose a folder to search, or open the file directly",
                path.display()
            ),
        }
    }
}

impl Error for WalkError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Root { source, .. } => Some(source),
            Self::InvalidMask { .. } | Self::InvalidMaxFiles { .. } | Self::NotAFolder { .. } => {
                None
            }
        }
    }
}
