use crate::BookmarkError;

/// Default most bookmarks in a session, over all sources: far more than
/// anyone sets by hand. **Provisional until a benchmark** confirms it.
pub const DEFAULT_MAX_BOOKMARKS: usize = 10_000;

/// Largest configurable number of bookmarks: the ceiling that
/// `settings.toml` checks, so that a limit that loads can always be applied.
pub use logsy_platform::MAX_BOOKMARKS_CEILING;

/// The validated most bookmarks a session holds, stale ones included.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BookmarkLimit(usize);

impl BookmarkLimit {
    /// At most `max` bookmarks.
    ///
    /// # Errors
    ///
    /// Returns [`BookmarkError::InvalidLimit`] if `max` is outside
    /// `1..=MAX_BOOKMARKS_CEILING`.
    pub fn new(max: usize) -> Result<Self, BookmarkError> {
        if (1..=MAX_BOOKMARKS_CEILING).contains(&max) {
            Ok(Self(max))
        } else {
            Err(BookmarkError::InvalidLimit {
                requested: max,
                max: MAX_BOOKMARKS_CEILING,
            })
        }
    }

    /// The most bookmarks.
    pub fn get(self) -> usize {
        self.0
    }
}

impl Default for BookmarkLimit {
    fn default() -> Self {
        Self(DEFAULT_MAX_BOOKMARKS)
    }
}
