use std::error::Error;
use std::fmt;

/// A search pattern that cannot be compiled. Each message says how to fix the
/// pattern.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum PatternError {
    /// The pattern is empty.
    Empty,
    /// The pattern contains a line feed or carriage return, or (for a regex)
    /// needs one to match. Search matches within one physical line, so such a
    /// pattern could never match; multiline search is deferred (product
    /// requirements).
    ContainsLineTerminator,
    /// The regular expression would compile to more than the configured size
    /// limit.
    RegexTooBig {
        /// The limit, in bytes.
        limit: usize,
    },
    /// The regular expression does not compile.
    InvalidRegex {
        /// The compiler's explanation, which points at the offending part of
        /// the pattern.
        message: String,
    },
}

impl fmt::Display for PatternError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Empty => formatter.write_str("the search pattern is empty: enter text to find"),
            Self::ContainsLineTerminator => formatter.write_str(
                "the search pattern contains a line break: search matches within one line, \
                 and multiline search is not supported yet; remove the line break or search \
                 for each line separately",
            ),
            Self::RegexTooBig { limit } => write!(
                formatter,
                "the regular expression is too large to compile within the {limit}-byte limit: \
                 simplify it, for example with smaller repetition counts or narrower classes \
                 (Unicode \\w and \\d are large; [a-zA-Z0-9_] and [0-9] are small)"
            ),
            Self::InvalidRegex { message } => {
                write!(formatter, "the regular expression is not valid:\n{message}")
            }
        }
    }
}

impl Error for PatternError {}
