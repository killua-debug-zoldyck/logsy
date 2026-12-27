use std::io;
use std::path::Path;

// Windows system error codes (winerror.h), written out rather than adding a
// Windows bindings crate for five constants.
const ERROR_FILE_NOT_FOUND: i32 = 2;
const ERROR_PATH_NOT_FOUND: i32 = 3;
const ERROR_ACCESS_DENIED: i32 = 5;
const ERROR_SHARING_VIOLATION: i32 = 32;
const ERROR_LOCK_VIOLATION: i32 = 33;

/// Why a source could not be opened, in terms a user can act on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum OpenFailure {
    /// The file or a folder on its path does not exist; it may have been
    /// deleted or rotated away.
    NotFound,
    /// The user's permissions do not allow reading the file.
    AccessDenied,
    /// Another process holds the file without sharing read access.
    InUse,
    /// The path names a folder, not a file.
    IsDirectory,
    /// Any other failure; the operating system error says more.
    Other,
}

impl OpenFailure {
    /// Classifies `error`, returned when opening `path` with
    /// [`SourceFile::open`](crate::SourceFile::open).
    ///
    /// Windows reports opening a folder as "access denied", so for that
    /// error this checks whether `path` is a folder, which touches the file
    /// system.
    pub fn classify(path: &Path, error: &io::Error) -> Self {
        match error.raw_os_error() {
            Some(ERROR_FILE_NOT_FOUND | ERROR_PATH_NOT_FOUND) => Self::NotFound,
            Some(ERROR_SHARING_VIOLATION | ERROR_LOCK_VIOLATION) => Self::InUse,
            Some(ERROR_ACCESS_DENIED) if path.is_dir() => Self::IsDirectory,
            Some(ERROR_ACCESS_DENIED) => Self::AccessDenied,
            _ => Self::Other,
        }
    }

    /// Classifies `error`, returned when listing a folder. Unlike
    /// [`classify`](Self::classify), "access denied" always means the user
    /// may not list it.
    pub fn classify_folder(error: &io::Error) -> Self {
        match error.raw_os_error() {
            Some(ERROR_FILE_NOT_FOUND | ERROR_PATH_NOT_FOUND) => Self::NotFound,
            Some(ERROR_SHARING_VIOLATION | ERROR_LOCK_VIOLATION) => Self::InUse,
            Some(ERROR_ACCESS_DENIED) => Self::AccessDenied,
            _ => Self::Other,
        }
    }

    /// What the user can do about a folder that cannot be listed.
    pub(crate) fn folder_hint(self) -> &'static str {
        match self {
            Self::NotFound => "the folder does not exist; check the path",
            Self::AccessDenied => {
                "you do not have permission to list it; ask its owner for read access"
            }
            Self::InUse => "another process is using it; try again later",
            Self::IsDirectory | Self::Other => "see the system error",
        }
    }
}
