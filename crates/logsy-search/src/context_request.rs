use crate::SearchError;

/// Most context lines on either side of a match, **provisional until
/// benchmarked**: each may be read up to the maximum line length.
pub const MAX_CONTEXT_LINES: u32 = 100;

/// How many lines to show before and after a match, validated.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ContextRequest {
    before: u32,
    after: u32,
}

impl ContextRequest {
    /// `before` lines before the match line and `after` lines after it.
    ///
    /// # Errors
    ///
    /// Returns [`SearchError::InvalidConfig`] if either exceeds
    /// [`MAX_CONTEXT_LINES`].
    pub fn new(before: u32, after: u32) -> Result<Self, SearchError> {
        for (setting, value) in [
            ("lines of context before", before),
            ("lines of context after", after),
        ] {
            if value > MAX_CONTEXT_LINES {
                return Err(SearchError::InvalidConfig {
                    setting,
                    value: value as usize,
                    min: 0,
                    max: MAX_CONTEXT_LINES as usize,
                });
            }
        }
        Ok(Self { before, after })
    }

    /// Lines before the match line.
    pub fn before(&self) -> u32 {
        self.before
    }

    /// Lines after the match line.
    pub fn after(&self) -> u32 {
        self.after
    }
}
