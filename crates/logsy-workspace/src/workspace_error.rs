use std::error::Error;
use std::fmt;
use std::io;
use std::path::{Path, PathBuf};

use rusqlite::ErrorCode;

/// Why a workspace could not be opened, read or saved. Messages name the
/// file, never its content.
#[derive(Debug)]
#[non_exhaustive]
pub enum WorkspaceError {
    /// Something is already at the path of a new workspace.
    AlreadyExists {
        /// The path.
        path: PathBuf,
    },
    /// There is no file at the path.
    Missing {
        /// The path.
        path: PathBuf,
    },
    /// The file could not be created or reached.
    Access {
        /// The path.
        path: PathBuf,
        /// Why.
        source: io::Error,
    },
    /// The file is something else than a Logsy workspace.
    NotAWorkspace {
        /// The file.
        path: PathBuf,
    },
    /// The workspace was written by a newer Logsy.
    NewerSchema {
        /// The workspace.
        path: PathBuf,
        /// Its schema version.
        found: i64,
        /// The newest version this Logsy reads.
        supported: u32,
    },
    /// The workspace is damaged.
    Damaged {
        /// The workspace.
        path: PathBuf,
        /// What SQLite found.
        detail: String,
    },
    /// Another program is writing the workspace.
    Busy {
        /// The workspace.
        path: PathBuf,
    },
    /// SQLite reported another problem, such as a full disk.
    Database {
        /// The workspace.
        path: PathBuf,
        /// The problem.
        source: rusqlite::Error,
    },
    /// Part of an investigation cannot be saved, because it could not be read
    /// back. Nothing was changed.
    InvalidState {
        /// Which part, such as `sources[2].path`.
        at: String,
        /// What is wrong, and what is acceptable.
        reason: String,
    },
    /// A document's name is not acceptable.
    InvalidName {
        /// Why, and what is acceptable.
        reason: &'static str,
    },
    /// A document of that kind already has this name.
    NameTaken {
        /// The name.
        name: String,
    },
    /// A document is larger than the limit.
    DocumentTooLarge {
        /// Its length, in bytes.
        len: u64,
        /// The limit, in bytes.
        max: usize,
    },
}

impl WorkspaceError {
    /// Classifies a database error about the workspace at `path`.
    pub(crate) fn from_database(path: &Path, error: rusqlite::Error) -> Self {
        let path = path.to_owned();
        match &error {
            rusqlite::Error::SqliteFailure(failure, _) => match failure.code {
                ErrorCode::DatabaseBusy | ErrorCode::DatabaseLocked => Self::Busy { path },
                ErrorCode::NotADatabase => Self::NotAWorkspace { path },
                ErrorCode::DatabaseCorrupt => Self::Damaged {
                    path,
                    detail: error.to_string(),
                },
                _ => Self::Database {
                    path,
                    source: error,
                },
            },
            // Text that is not UTF-8, or a value of the wrong type.
            rusqlite::Error::Utf8Error(..)
            | rusqlite::Error::FromSqlConversionFailure(..)
            | rusqlite::Error::InvalidColumnType(..) => Self::Damaged {
                path,
                detail: error.to_string(),
            },
            _ => Self::Database {
                path,
                source: error,
            },
        }
    }
}

impl fmt::Display for WorkspaceError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::AlreadyExists { path } => write!(
                formatter,
                "{} already exists and a new workspace never replaces anything: choose another \
                 name, or open it",
                path.display()
            ),
            Self::Missing { path } => {
                write!(formatter, "there is no workspace at {}", path.display())
            }
            Self::Access { path, source } => {
                write!(formatter, "could not open {}: {source}", path.display())
            }
            Self::NotAWorkspace { path } => {
                write!(formatter, "{} is not a Logsy workspace", path.display())
            }
            Self::NewerSchema {
                path,
                found,
                supported,
            } => write!(
                formatter,
                "the workspace {} was saved by a newer version of Logsy (schema {found}; this \
                 version reads up to {supported}): update Logsy to open it",
                path.display()
            ),
            Self::Damaged { path, detail } => write!(
                formatter,
                "the workspace {} is damaged ({detail}); it was not changed: restore a copy of it",
                path.display()
            ),
            Self::Busy { path } => write!(
                formatter,
                "another program is writing the workspace {}: try again",
                path.display()
            ),
            Self::Database { path, source } => write!(
                formatter,
                "the workspace {} could not be read or saved: {source}",
                path.display()
            ),
            Self::InvalidState { at, reason } => {
                write!(formatter, "the investigation was not saved: {at}: {reason}")
            }
            Self::InvalidName { reason } => formatter.write_str(reason),
            Self::NameTaken { name } => write!(
                formatter,
                "`{name}` already exists: choose another name, or replace it"
            ),
            Self::DocumentTooLarge { len, max } => write!(
                formatter,
                "the document is {len} bytes, above the {max}-byte limit"
            ),
        }
    }
}

impl Error for WorkspaceError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Access { source, .. } => Some(source),
            Self::Database { source, .. } => Some(source),
            Self::AlreadyExists { .. }
            | Self::Missing { .. }
            | Self::NotAWorkspace { .. }
            | Self::NewerSchema { .. }
            | Self::Damaged { .. }
            | Self::Busy { .. }
            | Self::InvalidState { .. }
            | Self::InvalidName { .. }
            | Self::NameTaken { .. }
            | Self::DocumentTooLarge { .. } => None,
        }
    }
}
