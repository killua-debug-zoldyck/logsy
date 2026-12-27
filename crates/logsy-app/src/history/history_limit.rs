use crate::HistoryError;

/// Default most sources in the session history: as many as one folder opens
/// by default. **Provisional**: the maintainer must confirm it.
pub const DEFAULT_MAX_HISTORY_ENTRIES: usize = 10_000;

/// Largest configurable session history.
pub const MAX_HISTORY_ENTRIES_CEILING: usize = 1_000_000;

/// The validated most sources in the session history. Open sources are always
/// listed, also beyond it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HistoryLimit(usize);

impl HistoryLimit {
    /// At most `max` sources.
    ///
    /// # Errors
    ///
    /// Returns [`HistoryError::InvalidLimit`] if `max` is outside
    /// `1..=MAX_HISTORY_ENTRIES_CEILING`.
    pub fn new(max: usize) -> Result<Self, HistoryError> {
        if (1..=MAX_HISTORY_ENTRIES_CEILING).contains(&max) {
            Ok(Self(max))
        } else {
            Err(HistoryError::InvalidLimit {
                requested: max,
                max: MAX_HISTORY_ENTRIES_CEILING,
            })
        }
    }

    /// The most sources.
    pub fn get(self) -> usize {
        self.0
    }
}

impl Default for HistoryLimit {
    fn default() -> Self {
        Self(DEFAULT_MAX_HISTORY_ENTRIES)
    }
}
