use std::error::Error;
use std::fmt;

use crate::ByteOffset;

/// Errors raised when constructing contract values.
///
/// These indicate a bug in the caller or exhausted identifiers, never
/// malformed log content: log bytes do not flow through this crate.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum ModelError {
    /// A span was requested whose start is after its end.
    InvalidSpan {
        /// The requested start.
        start: ByteOffset,
        /// The requested end.
        end: ByteOffset,
    },
    /// A source has used every representable file generation.
    GenerationOverflow,
    /// A line range was requested that starts at line 0, is empty or ends
    /// beyond the last representable line number.
    InvalidLineRange {
        /// The requested first line.
        first: u64,
        /// The requested number of lines.
        count: u64,
    },
}

impl fmt::Display for ModelError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSpan { start, end } => write!(
                formatter,
                "invalid byte span: start offset {} is after end offset {}",
                start.get(),
                end.get()
            ),
            Self::InvalidLineRange { first, count } => write!(
                formatter,
                "invalid line range: {count} lines from line {first}; line numbers start at 1 \
                 and a range has at least one line"
            ),
            Self::GenerationOverflow => formatter.write_str(
                "file generation limit reached for this source; close and reopen the source",
            ),
        }
    }
}

impl Error for ModelError {}
