use std::error::Error;
use std::fmt;

use logsy_document::DocumentErrorKind;
use logsy_search::{MAX_HIGHLIGHT_RULES, PatternError};

use crate::HighlightStyle;

/// What is wrong with a set of highlight rules.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum HighlightRulesProblem {
    /// The text is not a document of the highlight rules schema.
    Document(DocumentErrorKind),
    /// The name cannot be used.
    Name {
        /// Why, and what is acceptable.
        reason: &'static str,
    },
    /// There are no rules.
    NoRules,
    /// There are more rules than run on one line.
    TooManyRules {
        /// The number of rules.
        count: usize,
    },
    /// A rule holds no pattern, or two.
    NotOnePattern,
    /// A pattern that a live search would refuse as well.
    Pattern(PatternError),
    /// The style is not one of [`HighlightStyle::ALL`].
    UnknownStyle,
}

impl From<DocumentErrorKind> for HighlightRulesProblem {
    fn from(kind: DocumentErrorKind) -> Self {
        Self::Document(kind)
    }
}

impl fmt::Display for HighlightRulesProblem {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Document(kind) => kind.fmt(formatter),
            Self::Name { reason } => formatter.write_str(reason),
            Self::NoRules => formatter.write_str("add at least one [[rule]]"),
            Self::TooManyRules { count } => write!(
                formatter,
                "there are {count} rules, above the limit of {MAX_HIGHLIGHT_RULES}: remove some \
                 or combine them in a regular expression"
            ),
            Self::NotOnePattern => {
                formatter.write_str("give exactly one pattern here: either `literal` or `regex`")
            }
            Self::Pattern(error) => error.fmt(formatter),
            Self::UnknownStyle => {
                let names = HighlightStyle::ALL.map(HighlightStyle::name).join(", ");
                write!(formatter, "unknown style; the styles are: {names}")
            }
        }
    }
}

impl Error for HighlightRulesProblem {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Pattern(error) => Some(error),
            Self::Document(_)
            | Self::Name { .. }
            | Self::NoRules
            | Self::TooManyRules { .. }
            | Self::NotOnePattern
            | Self::UnknownStyle => None,
        }
    }
}
