use logsy_workspace::MAX_SAVED_TABS;

use crate::SessionError;

/// Default most open tabs. Each has a file that stays open and is watched.
/// **Provisional**: the maintainer must confirm it.
pub const DEFAULT_MAX_TABS: usize = 200;

/// Largest configurable number of tabs: as many as a saved investigation
/// holds. A source has at least one tab, so the sources fit as well, and
/// everything that can be open can be saved.
pub const MAX_TABS_CEILING: usize = MAX_SAVED_TABS;

/// The validated most open tabs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TabLimit(usize);

impl TabLimit {
    /// At most `max` tabs.
    ///
    /// # Errors
    ///
    /// Returns [`SessionError::InvalidTabLimit`] if `max` is outside
    /// `1..=MAX_TABS_CEILING`.
    pub fn new(max: usize) -> Result<Self, SessionError> {
        if (1..=MAX_TABS_CEILING).contains(&max) {
            Ok(Self(max))
        } else {
            Err(SessionError::InvalidTabLimit { requested: max })
        }
    }

    /// The most tabs.
    pub fn get(self) -> usize {
        self.0
    }
}

impl Default for TabLimit {
    fn default() -> Self {
        Self(DEFAULT_MAX_TABS)
    }
}
