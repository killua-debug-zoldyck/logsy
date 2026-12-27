use std::error::Error;
use std::fmt;

use logsy_index::IndexError;
use logsy_io::ReadError;
use logsy_model::ByteOffset;

/// Errors from configuring or running a search.
#[derive(Debug)]
#[non_exhaustive]
pub enum SearchError {
    /// A configuration value is outside its allowed range.
    InvalidConfig {
        /// Which setting.
        setting: &'static str,
        /// The requested value.
        value: usize,
        /// The smallest value allowed.
        min: usize,
        /// The largest value allowed.
        max: usize,
    },
    /// The source could not be opened or its encoding detected; the error
    /// says why, in terms the user can act on.
    Read(ReadError),
    /// Reading or splitting the source into lines failed, including a source
    /// that shrank while it was searched.
    Index(IndexError),
    /// A match could not be mapped back to source bytes. This is a defect in
    /// Logsy, reported rather than hidden.
    UnmappedMatch {
        /// Where the line containing the match starts.
        line_start: ByteOffset,
    },
}

impl fmt::Display for SearchError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidConfig {
                setting,
                value,
                min,
                max,
            } => write!(
                formatter,
                "invalid search {setting} of {value} bytes: it must be between {min} and {max}"
            ),
            Self::Read(error) => fmt::Display::fmt(error, formatter),
            Self::Index(error) => fmt::Display::fmt(error, formatter),
            Self::UnmappedMatch { line_start } => write!(
                formatter,
                "internal error: a match in the line at byte offset {} could not be mapped to \
                 source bytes; please report this",
                line_start.get()
            ),
        }
    }
}

impl Error for SearchError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Read(error) => Some(error),
            Self::Index(error) => Some(error),
            Self::InvalidConfig { .. } | Self::UnmappedMatch { .. } => None,
        }
    }
}

impl From<ReadError> for SearchError {
    fn from(error: ReadError) -> Self {
        Self::Read(error)
    }
}

impl From<IndexError> for SearchError {
    fn from(error: IndexError) -> Self {
        Self::Index(error)
    }
}
