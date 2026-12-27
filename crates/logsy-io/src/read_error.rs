use std::error::Error;
use std::fmt;
use std::io;
use std::path::PathBuf;

use logsy_model::{ByteOffset, ModelError};
use logsy_platform::OpenFailure;

/// Errors from opening or reading a source.
///
/// Variants that come from the operating system keep the underlying
/// [`io::Error`] as their [`source`](Error::source). Messages name paths and
/// offsets, never file content.
#[derive(Debug)]
#[non_exhaustive]
pub enum ReadError {
    /// The source could not be opened.
    Open {
        /// The path that was opened.
        path: PathBuf,
        /// Why, in terms the user can act on.
        reason: OpenFailure,
        /// The operating system error.
        source: io::Error,
    },
    /// The source's current length could not be read.
    Metadata {
        /// The source's path.
        path: PathBuf,
        /// The operating system error.
        source: io::Error,
    },
    /// A read failed.
    Read {
        /// The source's path.
        path: PathBuf,
        /// Where the failed read started.
        offset: ByteOffset,
        /// The operating system error.
        source: io::Error,
    },
    /// A read limit outside `1..=ceiling` was requested.
    InvalidReadLimit {
        /// The requested limit.
        requested: usize,
        /// The largest limit allowed.
        ceiling: usize,
    },
    /// A read asked for more bytes than the configured limit.
    ReadTooLarge {
        /// The number of bytes asked for.
        requested: u64,
        /// The configured limit.
        limit: usize,
    },
    /// A contract value could not be constructed.
    Model(ModelError),
}

impl fmt::Display for ReadError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Open {
                path,
                reason,
                source,
            } => write!(
                formatter,
                "cannot open {}: {} ({source})",
                path.display(),
                open_hint(*reason)
            ),
            Self::Metadata { path, source } => {
                write!(
                    formatter,
                    "cannot read the length of {}: {source}",
                    path.display()
                )
            }
            Self::Read {
                path,
                offset,
                source,
            } => write!(
                formatter,
                "cannot read {} at byte offset {}: {source}",
                path.display(),
                offset.get()
            ),
            Self::InvalidReadLimit { requested, ceiling } => write!(
                formatter,
                "invalid read limit of {requested} bytes: it must be between 1 and {ceiling}"
            ),
            Self::ReadTooLarge { requested, limit } => write!(
                formatter,
                "a read of {requested} bytes exceeds the limit of {limit} bytes; read in smaller pieces"
            ),
            Self::Model(error) => fmt::Display::fmt(error, formatter),
        }
    }
}

/// What the user can do about each kind of open failure.
fn open_hint(reason: OpenFailure) -> &'static str {
    match reason {
        OpenFailure::NotFound => "the file does not exist; it may have been deleted or rotated",
        OpenFailure::AccessDenied => "access is denied; check that your account may read the file",
        OpenFailure::InUse => {
            "another process holds the file without allowing others to read it; wait for it to release the file or close that program"
        }
        OpenFailure::IsDirectory => "this is a folder, not a file",
        _ => "the operating system refused",
    }
}

impl Error for ReadError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Open { source, .. }
            | Self::Metadata { source, .. }
            | Self::Read { source, .. } => Some(source),
            Self::Model(error) => Some(error),
            Self::InvalidReadLimit { .. } | Self::ReadTooLarge { .. } => None,
        }
    }
}

impl From<ModelError> for ReadError {
    fn from(error: ModelError) -> Self {
        Self::Model(error)
    }
}
