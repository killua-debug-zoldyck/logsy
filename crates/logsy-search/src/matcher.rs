use std::ops::{ControlFlow, Range};

use crate::literal_matcher::LiteralMatcher;
use crate::regex_matcher::RegexMatcher;
use crate::{LiteralPattern, PatternError, RegexLimits, RegexPattern};

/// A compiled search pattern, ready to run on lines of decoded text.
///
/// Matches never overlap and are reported leftmost first; a regex may also
/// report empty matches. Text ranges are
/// byte ranges of the UTF-8 text; [`search_source`](crate::search_source)
/// maps them back to source bytes.
#[derive(Clone, Debug)]
pub struct Matcher {
    kind: MatcherKind,
}

#[derive(Clone, Debug)]
enum MatcherKind {
    Literal(LiteralMatcher),
    Regex(RegexMatcher),
}

impl Matcher {
    /// Compiles a literal pattern.
    ///
    /// # Errors
    ///
    /// Returns [`PatternError::Empty`] for empty text and
    /// [`PatternError::ContainsLineTerminator`] for text containing LF or CR.
    pub fn literal(pattern: &LiteralPattern) -> Result<Self, PatternError> {
        Ok(Self {
            kind: MatcherKind::Literal(LiteralMatcher::new(pattern)?),
        })
    }

    /// Compiles a regular expression within `limits`.
    ///
    /// # Errors
    ///
    /// Returns [`PatternError::Empty`] for an empty pattern,
    /// [`PatternError::InvalidRegex`], with the compiler's explanation, for a
    /// pattern that does not compile, [`PatternError::RegexTooBig`] for one
    /// that would exceed the size limit, and
    /// [`PatternError::ContainsLineTerminator`] for one that needs a line
    /// break.
    pub fn regex(pattern: &RegexPattern, limits: &RegexLimits) -> Result<Self, PatternError> {
        Ok(Self {
            kind: MatcherKind::Regex(RegexMatcher::new(pattern, limits)?),
        })
    }

    /// Calls `visit` with the byte range of each match in `text`, one line
    /// without its terminator, in order, until it breaks.
    pub fn for_each_match<T>(
        &self,
        text: &str,
        visit: impl FnMut(Range<usize>) -> ControlFlow<T>,
    ) -> ControlFlow<T> {
        match &self.kind {
            MatcherKind::Literal(literal) => literal.for_each_match(text, visit),
            MatcherKind::Regex(regex) => regex.for_each_match(text, visit),
        }
    }
}
