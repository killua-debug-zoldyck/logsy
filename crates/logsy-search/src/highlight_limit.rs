use crate::SearchError;

/// Default most bytes of one line's decoded text that are examined for
/// highlights, 64 KiB: more than any screen shows of one line.
/// **Provisional**: the maintainer must confirm it.
pub const DEFAULT_MAX_HIGHLIGHT_LEN: usize = 64 * 1024;

/// Largest configurable length, 1 MiB.
pub const MAX_HIGHLIGHT_LEN_CEILING: usize = 1024 * 1024;

/// The validated most bytes of one line's decoded text that are examined for
/// highlights. It bounds the time and memory that drawing one line takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HighlightLimit(usize);

impl HighlightLimit {
    /// At most `max` bytes.
    ///
    /// # Errors
    ///
    /// Returns [`SearchError::InvalidConfig`] if `max` is outside
    /// `1..=MAX_HIGHLIGHT_LEN_CEILING`.
    pub fn new(max: usize) -> Result<Self, SearchError> {
        if (1..=MAX_HIGHLIGHT_LEN_CEILING).contains(&max) {
            Ok(Self(max))
        } else {
            Err(SearchError::InvalidConfig {
                setting: "highlight length",
                value: max,
                min: 1,
                max: MAX_HIGHLIGHT_LEN_CEILING,
            })
        }
    }

    /// The most bytes.
    pub fn get(self) -> usize {
        self.0
    }
}

impl Default for HighlightLimit {
    fn default() -> Self {
        Self(DEFAULT_MAX_HIGHLIGHT_LEN)
    }
}
