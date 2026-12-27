use crate::PreviewError;

/// Default most records in a preview: a few screens full. **Provisional**:
/// the maintainer must confirm it.
pub const DEFAULT_PREVIEW_RECORDS: usize = 100;

/// Largest configurable preview.
pub const MAX_PREVIEW_RECORDS: usize = 1_000;

/// The validated most records in a preview.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PreviewLimit(usize);

impl PreviewLimit {
    /// At most `max` records.
    ///
    /// # Errors
    ///
    /// Returns [`PreviewError::InvalidLimit`] if `max` is outside
    /// `1..=MAX_PREVIEW_RECORDS`.
    pub fn new(max: usize) -> Result<Self, PreviewError> {
        if (1..=MAX_PREVIEW_RECORDS).contains(&max) {
            Ok(Self(max))
        } else {
            Err(PreviewError::InvalidLimit { requested: max })
        }
    }

    /// The most records.
    pub fn get(self) -> usize {
        self.0
    }
}

impl Default for PreviewLimit {
    fn default() -> Self {
        Self(DEFAULT_PREVIEW_RECORDS)
    }
}
