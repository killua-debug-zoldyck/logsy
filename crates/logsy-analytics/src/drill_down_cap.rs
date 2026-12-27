use crate::DrillDownError;

/// Default most records that drilling down into a chart returns. More than
/// anyone reads one by one; a timeline shows the rest. **Provisional**: the
/// maintainer must confirm it.
pub const DEFAULT_DRILL_DOWN_CAP: usize = 10_000;

/// Largest configurable cap, about 50 MB of references.
pub const MAX_DRILL_DOWN_CAP: usize = 1_000_000;

/// The validated most records that drilling down returns. All are counted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DrillDownCap(usize);

impl DrillDownCap {
    /// At most `max` records.
    ///
    /// # Errors
    ///
    /// Returns [`DrillDownError::InvalidCap`] if `max` is outside
    /// `1..=MAX_DRILL_DOWN_CAP`.
    pub fn new(max: usize) -> Result<Self, DrillDownError> {
        if (1..=MAX_DRILL_DOWN_CAP).contains(&max) {
            Ok(Self(max))
        } else {
            Err(DrillDownError::InvalidCap { requested: max })
        }
    }

    /// The most records.
    pub fn get(self) -> usize {
        self.0
    }
}

impl Default for DrillDownCap {
    fn default() -> Self {
        Self(DEFAULT_DRILL_DOWN_CAP)
    }
}
