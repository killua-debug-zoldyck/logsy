use std::ops::{ControlFlow, Range};

use regex::Regex;

use crate::{PatternError, RegexLimits, RegexPattern, compile_regex};

/// A compiled [`RegexPattern`]: finds non-overlapping matches, leftmost first,
/// within one line of decoded text. Empty matches are reported, at most one
/// per position.
#[derive(Clone, Debug)]
pub(crate) struct RegexMatcher {
    regex: Regex,
}

impl RegexMatcher {
    pub(crate) fn new(pattern: &RegexPattern, limits: &RegexLimits) -> Result<Self, PatternError> {
        Ok(Self {
            regex: compile_regex(pattern, limits)?,
        })
    }

    /// Calls `visit` with the text byte range of each match in `text`, in
    /// order, until it breaks.
    pub(crate) fn for_each_match<T>(
        &self,
        text: &str,
        mut visit: impl FnMut(Range<usize>) -> ControlFlow<T>,
    ) -> ControlFlow<T> {
        for found in self.regex.find_iter(text) {
            visit(found.range())?;
        }
        ControlFlow::Continue(())
    }
}
