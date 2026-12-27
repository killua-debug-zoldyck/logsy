use crate::RecentFilesError;

/// Default most files in the recent-files list: as many as a menu shows.
/// **Provisional**: the maintainer must confirm it.
pub const DEFAULT_MAX_RECENT_FILES: usize = 20;

/// Largest configurable list, and the most entries a stored one may have.
pub const MAX_RECENT_FILES_CEILING: usize = 100;

/// The validated most files in the recent-files list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RecentFilesLimit(usize);

impl RecentFilesLimit {
    /// At most `max` files.
    ///
    /// # Errors
    ///
    /// Returns [`RecentFilesError::InvalidLimit`] if `max` is outside
    /// `1..=MAX_RECENT_FILES_CEILING`.
    pub fn new(max: usize) -> Result<Self, RecentFilesError> {
        if (1..=MAX_RECENT_FILES_CEILING).contains(&max) {
            Ok(Self(max))
        } else {
            Err(RecentFilesError::InvalidLimit {
                requested: max,
                max: MAX_RECENT_FILES_CEILING,
            })
        }
    }

    /// The most files.
    pub fn get(self) -> usize {
        self.0
    }
}

impl Default for RecentFilesLimit {
    fn default() -> Self {
        Self(DEFAULT_MAX_RECENT_FILES)
    }
}
