use crate::SelectionError;

/// Default most source bytes one copy may take, 16 MiB: far more than is
/// pasted by hand, and small enough that the text never strains memory.
/// **Provisional**: the maintainer must confirm it.
pub const DEFAULT_MAX_COPY_BYTES: u64 = 16 * 1024 * 1024;

/// Largest configurable copy, 256 MiB.
pub const MAX_COPY_BYTES_CEILING: u64 = 256 * 1024 * 1024;

const _: () = assert!(DEFAULT_MAX_COPY_BYTES <= MAX_COPY_BYTES_CEILING);

/// The validated most source bytes one copy may take.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CopyLimit(u64);

impl CopyLimit {
    /// At most `max` source bytes per copy.
    ///
    /// # Errors
    ///
    /// Returns [`SelectionError::InvalidCopyLimit`] if `max` is outside
    /// `1..=MAX_COPY_BYTES_CEILING`.
    pub const fn new(max: u64) -> Result<Self, SelectionError> {
        if max == 0 || max > MAX_COPY_BYTES_CEILING {
            return Err(SelectionError::InvalidCopyLimit {
                requested: max,
                max: MAX_COPY_BYTES_CEILING,
            });
        }
        Ok(Self(max))
    }

    /// The most source bytes.
    pub const fn get(self) -> u64 {
        self.0
    }
}

impl Default for CopyLimit {
    fn default() -> Self {
        Self(DEFAULT_MAX_COPY_BYTES)
    }
}
