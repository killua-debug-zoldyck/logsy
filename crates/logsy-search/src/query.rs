use std::convert::Infallible;
use std::ops::{ControlFlow, Range};

use crate::{Matcher, SearchError};

/// Most patterns in one query, include and exclude together, **provisional
/// until benchmarked**: every pattern runs on every line, so the count bounds the
/// cost per line.
pub const MAX_QUERY_PATTERNS: usize = 32;

/// What a search looks for: one or more include patterns and any number of
/// exclude patterns.
///
/// # Precedence
///
/// A line is a result when at least one include pattern matches it and no
/// exclude pattern matches anywhere in it: exclusion wins. The matches
/// reported for a result line are those of every include pattern, ordered by
/// position (start, then end) and then by pattern order; overlapping matches
/// of different patterns are all reported, each tagged with its include
/// pattern's index in [`SearchMatch::pattern`](crate::SearchMatch::pattern).
/// Exclude patterns only remove lines; their matches are not reported.
#[derive(Clone, Debug)]
pub struct Query {
    include: Vec<Matcher>,
    exclude: Vec<Matcher>,
}

impl Query {
    /// A query from compiled include and exclude patterns, in the order their
    /// indexes refer to.
    ///
    /// # Errors
    ///
    /// Returns [`SearchError::InvalidConfig`] if there is no include pattern
    /// or if there are more than [`MAX_QUERY_PATTERNS`] patterns in all.
    pub fn new(include: Vec<Matcher>, exclude: Vec<Matcher>) -> Result<Self, SearchError> {
        if include.is_empty() {
            return Err(SearchError::InvalidConfig {
                setting: "number of include patterns",
                value: 0,
                min: 1,
                max: MAX_QUERY_PATTERNS,
            });
        }
        let patterns = include.len() + exclude.len();
        if patterns > MAX_QUERY_PATTERNS {
            return Err(SearchError::InvalidConfig {
                setting: "number of patterns",
                value: patterns,
                min: 1,
                max: MAX_QUERY_PATTERNS,
            });
        }
        Ok(Self { include, exclude })
    }

    /// Calls `visit` with the include pattern index and text byte range of
    /// each match in `text`, one line without its terminator, in the order
    /// described above, until it breaks. `scratch` is reused between lines to
    /// order the matches of several patterns.
    pub(crate) fn for_each_match<T>(
        &self,
        text: &str,
        scratch: &mut Vec<(Range<usize>, usize)>,
        mut visit: impl FnMut(usize, Range<usize>) -> ControlFlow<T>,
    ) -> ControlFlow<T> {
        if let ([only], []) = (self.include.as_slice(), self.exclude.as_slice()) {
            return only.for_each_match(text, |range| visit(0, range));
        }
        scratch.clear();
        for (index, matcher) in self.include.iter().enumerate() {
            let ControlFlow::Continue(()) = matcher.for_each_match(text, |range| {
                scratch.push((range, index));
                ControlFlow::<Infallible>::Continue(())
            });
        }
        if scratch.is_empty() || self.is_excluded(text) {
            return ControlFlow::Continue(());
        }
        scratch.sort_unstable_by_key(|(range, index)| (range.start, range.end, *index));
        for (range, index) in scratch.drain(..) {
            visit(index, range)?;
        }
        ControlFlow::Continue(())
    }

    /// Whether `text`, one line or one value without line terminators, is a
    /// result: an include pattern matches it and no exclude pattern does.
    /// Field search uses it to test extracted values.
    pub fn is_match(&self, text: &str) -> bool {
        let included = self.include.iter().any(|matcher| {
            matcher
                .for_each_match(text, |_| ControlFlow::Break(()))
                .is_break()
        });
        included && !self.is_excluded(text)
    }

    fn is_excluded(&self, text: &str) -> bool {
        self.exclude.iter().any(|matcher| {
            matcher
                .for_each_match(text, |_| ControlFlow::Break(()))
                .is_break()
        })
    }
}

/// A query with one include pattern and no exclusions.
impl From<Matcher> for Query {
    fn from(matcher: Matcher) -> Self {
        Self {
            include: vec![matcher],
            exclude: Vec::new(),
        }
    }
}
