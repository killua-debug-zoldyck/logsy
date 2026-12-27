use std::error::Error;
use std::fmt;
use std::io;
use std::path::PathBuf;

use logsy_document::{DocumentError, KeyLocation};

/// Why the recent-files list could not be used or saved. Messages name
/// Logsy's own file, never the listed ones.
#[derive(Debug)]
#[non_exhaustive]
pub enum RecentFilesError {
    /// The file exists but could not be read.
    Read {
        /// The file of the list.
        path: PathBuf,
        /// Why.
        source: io::Error,
    },
    /// The file's content is not a usable list.
    Content {
        /// The file of the list.
        path: PathBuf,
        /// What is wrong with it.
        problem: RecentFilesProblem,
    },
    /// The list could not be written. The file that was there, if any, is
    /// unchanged.
    Write {
        /// The file of the list.
        path: PathBuf,
        /// Why.
        source: io::Error,
    },
    /// The unusable file could not be kept aside, so it was not replaced.
    KeepAside {
        /// The file of the list.
        path: PathBuf,
        /// Why.
        source: io::Error,
    },
    /// The limit is outside its allowed range.
    InvalidLimit {
        /// The requested limit.
        requested: usize,
        /// The largest limit allowed; the smallest is 1.
        max: usize,
    },
}

/// What is wrong with the content of a recent-files file.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum RecentFilesProblem {
    /// It is not valid UTF-8 text.
    NotUtf8,
    /// It is not a document of this schema.
    Document(DocumentError),
    /// An entry is not the full path of a file.
    NotAFullPath {
        /// The entry.
        location: KeyLocation,
    },
    /// It has more entries than any list may have.
    TooMany {
        /// The list.
        location: KeyLocation,
        /// The most entries allowed.
        max: usize,
    },
}

impl From<DocumentError> for RecentFilesProblem {
    fn from(error: DocumentError) -> Self {
        Self::Document(error)
    }
}

impl fmt::Display for RecentFilesProblem {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotUtf8 => formatter.write_str("the file is not valid UTF-8 text"),
            Self::Document(error) => error.fmt(formatter),
            Self::NotAFullPath { location } => {
                write!(formatter, "{location}must be the full path of a file")
            }
            Self::TooMany { location, max } => {
                write!(formatter, "{location}there may be at most {max} entries")
            }
        }
    }
}

impl fmt::Display for RecentFilesError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Read { path, source } => write!(
                formatter,
                "could not read the recent-files list {}: {source}",
                path.display()
            ),
            Self::Content { path, problem } => write!(
                formatter,
                "the recent-files list {} is not usable: {problem}",
                path.display()
            ),
            Self::Write { path, source } => write!(
                formatter,
                "could not save the recent-files list {}: {source}",
                path.display()
            ),
            Self::KeepAside { path, source } => write!(
                formatter,
                "the recent-files list {} is not usable and a copy could not be kept, so it was \
                 not replaced: {source}",
                path.display()
            ),
            Self::InvalidLimit { requested, max } => write!(
                formatter,
                "invalid limit of {requested} recent files: it must be between 1 and {max}"
            ),
        }
    }
}

impl Error for RecentFilesProblem {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Document(error) => Some(error),
            Self::NotUtf8 | Self::NotAFullPath { .. } | Self::TooMany { .. } => None,
        }
    }
}

impl Error for RecentFilesError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Read { source, .. }
            | Self::Write { source, .. }
            | Self::KeepAside { source, .. } => Some(source),
            Self::Content { problem, .. } => Some(problem),
            Self::InvalidLimit { .. } => None,
        }
    }
}
