use std::error::Error;
use std::fmt;

use logsy_io::ReadError;
use logsy_model::{ByteOffset, FileGeneration};

/// Errors from building or querying a line index.
#[derive(Debug)]
#[non_exhaustive]
pub enum IndexError {
    /// A checkpoint interval outside `1..=max` was requested.
    InvalidCheckpointInterval {
        /// The requested interval.
        requested: u64,
        /// The largest interval allowed.
        max: u64,
    },
    /// A scan or read chunk of zero bytes was requested.
    InvalidChunkLen {
        /// The requested length.
        requested: usize,
    },
    /// A maximum line length of zero bytes was requested.
    InvalidMaxLineLen {
        /// The requested length.
        requested: usize,
    },
    /// Reading the source failed.
    Read(ReadError),
    /// More bytes were appended than a 64-bit offset can address.
    OffsetOverflow,
    /// The source no longer matches what was indexed, for example because it
    /// was truncated or rewritten. The index must be rebuilt for the new file
    /// generation.
    SourceChanged {
        /// Where the mismatch was found.
        offset: ByteOffset,
    },
    /// The scan's cancellation token was cancelled (see
    /// [`LineScanner::cancelled_by`](crate::LineScanner::cancelled_by)). This
    /// is a normal outcome, not a fault of the source.
    Cancelled,
    /// A query, append or reset named a file generation that is not the
    /// index's current one: the source was truncated, rotated or replaced,
    /// so line numbers and offsets of that generation no longer apply.
    StaleGeneration {
        /// The generation named.
        requested: FileGeneration,
        /// The index's generation.
        current: FileGeneration,
    },
}

impl fmt::Display for IndexError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidCheckpointInterval { requested, max } => write!(
                formatter,
                "invalid checkpoint interval of {requested} lines: it must be between 1 and {max}"
            ),
            Self::InvalidChunkLen { requested } => {
                write!(
                    formatter,
                    "invalid chunk length of {requested} bytes: it must be at least 1"
                )
            }
            Self::InvalidMaxLineLen { requested } => write!(
                formatter,
                "invalid maximum line length of {requested} bytes: it must be at least 1"
            ),
            Self::Read(error) => fmt::Display::fmt(error, formatter),
            Self::OffsetOverflow => {
                formatter.write_str("source is larger than a 64-bit offset can address")
            }
            Self::SourceChanged { offset } => write!(
                formatter,
                "the source changed since it was indexed (detected at byte offset {}); reindex it",
                offset.get()
            ),
            Self::Cancelled => formatter.write_str("cancelled"),
            Self::StaleGeneration { requested, current } => write!(
                formatter,
                "file generation {} of the source is no longer current (now {}): the file was \
                 truncated, rotated or replaced, so its line numbers and offsets no longer apply",
                requested.get(),
                current.get()
            ),
        }
    }
}

impl Error for IndexError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Read(error) => Some(error),
            Self::InvalidCheckpointInterval { .. }
            | Self::InvalidChunkLen { .. }
            | Self::InvalidMaxLineLen { .. }
            | Self::OffsetOverflow
            | Self::SourceChanged { .. }
            | Self::Cancelled
            | Self::StaleGeneration { .. } => None,
        }
    }
}

impl From<ReadError> for IndexError {
    fn from(error: ReadError) -> Self {
        Self::Read(error)
    }
}
