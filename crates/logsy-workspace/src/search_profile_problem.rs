use std::error::Error;
use std::fmt;

use logsy_document::DocumentErrorKind;
use logsy_search::{MAX_QUERY_PATTERNS, PatternError};

/// What is wrong with a search profile.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum SearchProfileProblem {
    /// The text is not a document of the search profile schema.
    Document(DocumentErrorKind),
    /// The name cannot be used.
    Name {
        /// Why, and what is acceptable.
        reason: &'static str,
    },
    /// There is nothing to search for.
    NoIncludePattern,
    /// There are more patterns than one query takes.
    TooManyPatterns {
        /// The number of include and exclude patterns.
        count: usize,
    },
    /// A pattern table holds no pattern, or two.
    NotOnePattern,
    /// A pattern that a live search would refuse as well.
    Pattern(PatternError),
}

impl From<DocumentErrorKind> for SearchProfileProblem {
    fn from(kind: DocumentErrorKind) -> Self {
        Self::Document(kind)
    }
}

impl fmt::Display for SearchProfileProblem {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Document(kind) => kind.fmt(formatter),
            Self::Name { reason } => formatter.write_str(reason),
            Self::NoIncludePattern => formatter
                .write_str("a search needs at least one [[include]] pattern: add what to find"),
            Self::TooManyPatterns { count } => write!(
                formatter,
                "the search has {count} include and exclude patterns, above the limit of \
                 {MAX_QUERY_PATTERNS}: remove some or combine them in a regular expression"
            ),
            Self::NotOnePattern => {
                formatter.write_str("give exactly one pattern here: either `literal` or `regex`")
            }
            Self::Pattern(error) => error.fmt(formatter),
        }
    }
}

impl Error for SearchProfileProblem {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Pattern(error) => Some(error),
            Self::Document(_)
            | Self::Name { .. }
            | Self::NoIncludePattern
            | Self::TooManyPatterns { .. }
            | Self::NotOnePattern => None,
        }
    }
}
