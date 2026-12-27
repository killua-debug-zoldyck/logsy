use std::error::Error;
use std::fmt;

/// The check could not run. It must never be treated as a pass.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum CheckError {
    /// The `cargo metadata` output is not usable.
    Metadata(String),
    /// The `cargo tree` output is not usable.
    Tree(String),
    /// A line of the policy file is malformed.
    Policy {
        /// 1-based line number in the policy file.
        line: usize,
        /// What is wrong with the line.
        reason: String,
    },
    /// A licence text could not be read.
    LicenceText {
        /// The package or data that the text belongs to, and the file name.
        what: String,
        /// Why it could not be read.
        reason: String,
    },
}

impl fmt::Display for CheckError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Metadata(reason) => write!(formatter, "invalid cargo metadata: {reason}"),
            Self::Tree(reason) => write!(formatter, "invalid cargo tree output: {reason}"),
            Self::Policy { line, reason } => {
                write!(formatter, "invalid licence policy at line {line}: {reason}")
            }
            Self::LicenceText { what, reason } => {
                write!(formatter, "cannot read the licence text {what}: {reason}")
            }
        }
    }
}

impl Error for CheckError {}
