use std::error::Error;
use std::fmt;

use logsy_io::ReadError;
use logsy_model::{ByteOffset, FileGeneration};

/// Why a selection could not be extended or copied.
#[derive(Debug)]
#[non_exhaustive]
pub enum SelectionError {
    /// The selection belongs to another file generation than the one the
    /// source is on: the file was rotated, truncated or replaced.
    StaleGeneration {
        /// The selection's generation.
        given: FileGeneration,
        /// The source's current generation.
        current: FileGeneration,
    },
    /// The selection is longer than the copy limit. Nothing was copied.
    TooLarge {
        /// Source bytes selected.
        bytes: u64,
        /// The limit.
        max: u64,
    },
    /// The source ends before the selection does; it was truncated.
    SourceChanged {
        /// Where the source ends now.
        offset: ByteOffset,
    },
    /// Reading the source failed.
    Read(ReadError),
    /// The copy limit is outside its allowed range.
    InvalidCopyLimit {
        /// The requested limit.
        requested: u64,
        /// The largest limit allowed; the smallest is 1.
        max: u64,
    },
}

impl fmt::Display for SelectionError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::StaleGeneration { given, current } => write!(
                formatter,
                "the selection was made in file generation {} and the source is now on {}: the \
                 file was rotated, truncated or replaced; select the text again",
                given.get(),
                current.get()
            ),
            Self::TooLarge { bytes, max } => write!(
                formatter,
                "the selection is {bytes} bytes long and at most {max} can be copied at once: \
                 select less, or export the records instead"
            ),
            Self::SourceChanged { offset } => write!(
                formatter,
                "the source now ends at byte offset {}, before the end of the selection: it was \
                 truncated; select the text again",
                offset.get()
            ),
            Self::Read(error) => fmt::Display::fmt(error, formatter),
            Self::InvalidCopyLimit { requested, max } => write!(
                formatter,
                "invalid copy limit of {requested} bytes: it must be between 1 and {max}"
            ),
        }
    }
}

impl Error for SelectionError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Read(error) => Some(error),
            Self::StaleGeneration { .. }
            | Self::TooLarge { .. }
            | Self::SourceChanged { .. }
            | Self::InvalidCopyLimit { .. } => None,
        }
    }
}

impl From<ReadError> for SelectionError {
    fn from(error: ReadError) -> Self {
        Self::Read(error)
    }
}
