use crate::SearchError;

/// Default number of matches kept for display,
/// **provisional until a benchmark** confirms it. About 48 MB of results.
pub const DEFAULT_RESULT_CAP: u64 = 1_000_000;

/// Largest configurable cap, which bounds result memory at about 480 MB. It
/// is defined in `logsy-model`, where `settings.toml` is checked against it.
pub use logsy_model::MAX_RESULT_CAP;

/// The validated maximum number of matches a [`SearchResults`] keeps. Matches
/// beyond it are still counted.
///
/// [`SearchResults`]: crate::SearchResults
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ResultCap(u64);

impl ResultCap {
    /// A cap of `limit` matches.
    ///
    /// # Errors
    ///
    /// Returns [`SearchError::InvalidConfig`] if `limit` is outside
    /// `1..=MAX_RESULT_CAP`.
    pub fn new(limit: u64) -> Result<Self, SearchError> {
        if (1..=MAX_RESULT_CAP).contains(&limit) {
            Ok(Self(limit))
        } else {
            Err(SearchError::InvalidConfig {
                setting: "result cap",
                value: usize::try_from(limit).unwrap_or(usize::MAX),
                min: 1,
                max: MAX_RESULT_CAP as usize,
            })
        }
    }

    /// The cap.
    pub fn get(self) -> u64 {
        self.0
    }
}

impl Default for ResultCap {
    fn default() -> Self {
        Self(DEFAULT_RESULT_CAP)
    }
}
