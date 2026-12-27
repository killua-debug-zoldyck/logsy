use std::error::Error;
use std::fmt;

/// The inputs could not be checked. Unlike a [`Violation`](crate::Violation),
/// this means the check did not run, so it must never be treated as a pass.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum CheckError {
    /// The `cargo metadata` output is not usable.
    Metadata(String),
    /// An allowlist line is malformed.
    Allowlist {
        /// 1-based line number in the allowlist file.
        line: usize,
        /// What is wrong with the line.
        reason: String,
    },
}

impl fmt::Display for CheckError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Metadata(reason) => write!(formatter, "invalid cargo metadata: {reason}"),
            Self::Allowlist { line, reason } => {
                write!(formatter, "invalid allowlist at line {line}: {reason}")
            }
        }
    }
}

impl Error for CheckError {}
