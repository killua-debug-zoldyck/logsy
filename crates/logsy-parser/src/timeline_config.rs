use logsy_search::SearchConfig;

use crate::{MergeConfig, TimelineError};

/// Default most entries a timeline keeps. At 80 bytes each that is 40 MB.
/// **Provisional**: the maintainer must confirm it.
pub const DEFAULT_TIMELINE_CAP: usize = 500_000;

/// Largest configurable cap, 800 MB of entries.
pub const MAX_TIMELINE_CAP: usize = 10_000_000;

/// Most sources one timeline reads side by side, each with its own line
/// buffer. **Provisional**: the maintainer must confirm it.
pub const MAX_TIMELINE_SOURCES: usize = 256;

/// The validated most entries a [`Timeline`](crate::Timeline) keeps. Events
/// beyond it are still counted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TimelineCap(usize);

impl TimelineCap {
    /// A cap of `max` entries.
    ///
    /// # Errors
    ///
    /// Returns [`TimelineError::InvalidCap`] if `max` is outside
    /// `1..=MAX_TIMELINE_CAP`.
    pub fn new(max: usize) -> Result<Self, TimelineError> {
        if (1..=MAX_TIMELINE_CAP).contains(&max) {
            Ok(Self(max))
        } else {
            Err(TimelineError::InvalidCap { requested: max })
        }
    }

    /// The most entries.
    pub fn get(self) -> usize {
        self.0
    }
}

impl Default for TimelineCap {
    fn default() -> Self {
        Self(DEFAULT_TIMELINE_CAP)
    }
}

/// Limits of building a timeline.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TimelineConfig {
    /// The reorder window and the events the merge holds.
    pub merge: MergeConfig,
    /// The most entries kept.
    pub cap: TimelineCap,
    /// How each source's lines are read.
    pub search: SearchConfig,
}
