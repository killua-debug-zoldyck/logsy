use logsy_search::{LiteralPattern, Matcher, PatternError, RegexLimits, RegexPattern};

/// One pattern of a saved search, a redaction rule or a highlight rule, with
/// its options, as `logsy-search` takes it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PatternSpec {
    /// Exact text.
    Literal(LiteralPattern),
    /// A regular expression.
    Regex(RegexPattern),
}

impl PatternSpec {
    /// The key that holds the pattern in the text formats.
    pub(crate) fn key(&self) -> &'static str {
        match self {
            Self::Literal(_) => "literal",
            Self::Regex(_) => "regex",
        }
    }

    pub(crate) fn compile(&self, limits: &RegexLimits) -> Result<Matcher, PatternError> {
        match self {
            Self::Literal(pattern) => Matcher::literal(pattern),
            Self::Regex(pattern) => Matcher::regex(pattern, limits),
        }
    }
}
