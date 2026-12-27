use std::error::Error;
use std::fmt;
use std::io;
use std::path::PathBuf;

use logsy_document::{DocumentError, KeyLocation};

/// Why a settings file could not be used or saved. Messages name the file.
#[derive(Debug)]
#[non_exhaustive]
pub enum SettingsError {
    /// The file exists but could not be read.
    Read {
        /// The settings file.
        path: PathBuf,
        /// Why.
        source: io::Error,
    },
    /// The file's content is not usable settings.
    Content {
        /// The settings file.
        path: PathBuf,
        /// What is wrong with it.
        problem: SettingsProblem,
    },
    /// A preference to save is outside its range, so nothing was written:
    /// the file would have been refused when loaded.
    Rejected {
        /// The settings file.
        path: PathBuf,
        /// Which preference, and its range.
        problem: SettingsProblem,
    },
    /// The settings could not be written. The file that was there, if any,
    /// is unchanged.
    Write {
        /// The settings file.
        path: PathBuf,
        /// Why.
        source: io::Error,
    },
    /// The damaged file could not be kept aside, so it was not replaced.
    KeepAside {
        /// The settings file.
        path: PathBuf,
        /// Why.
        source: io::Error,
    },
}

/// What is wrong with a settings file's content.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum SettingsProblem {
    /// It is not valid UTF-8 text.
    NotUtf8,
    /// It is not a document of this settings schema.
    Document(DocumentError),
    /// A preference is outside its range.
    OutOfRange {
        /// The preference.
        location: KeyLocation,
        /// The smallest value allowed.
        min: u64,
        /// The largest value allowed.
        max: u64,
    },
    /// A name is empty or too long.
    NameLength {
        /// The preference.
        location: KeyLocation,
        /// The most characters allowed.
        max: usize,
    },
}

impl From<DocumentError> for SettingsProblem {
    fn from(error: DocumentError) -> Self {
        Self::Document(error)
    }
}

impl fmt::Display for SettingsProblem {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotUtf8 => formatter.write_str("the file is not valid UTF-8 text"),
            Self::Document(error) => error.fmt(formatter),
            Self::OutOfRange { location, min, max } => {
                write!(formatter, "{location}must be between {min} and {max}")
            }
            Self::NameLength { location, max } => {
                write!(
                    formatter,
                    "{location}must be a name of 1 to {max} characters"
                )
            }
        }
    }
}

impl fmt::Display for SettingsError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Read { path, source } => write!(
                formatter,
                "could not read the settings file {}: {source}",
                path.display()
            ),
            Self::Content { path, problem } => write!(
                formatter,
                "the settings file {} is not usable: {problem}",
                path.display()
            ),
            Self::Rejected { path, problem } => write!(
                formatter,
                "the settings were not saved to {}: {problem}",
                path.display()
            ),
            Self::Write { path, source } => write!(
                formatter,
                "could not save the settings file {}: {source}",
                path.display()
            ),
            Self::KeepAside { path, source } => write!(
                formatter,
                "the settings file {} is not usable and a copy could not be kept, so it was not \
                 replaced: {source}",
                path.display()
            ),
        }
    }
}

impl Error for SettingsProblem {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Document(error) => Some(error),
            Self::NotUtf8 | Self::OutOfRange { .. } | Self::NameLength { .. } => None,
        }
    }
}

impl Error for SettingsError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Read { source, .. }
            | Self::Write { source, .. }
            | Self::KeepAside { source, .. } => Some(source),
            Self::Content { problem, .. } | Self::Rejected { problem, .. } => Some(problem),
        }
    }
}
