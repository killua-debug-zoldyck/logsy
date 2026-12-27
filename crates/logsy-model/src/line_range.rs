use crate::ModelError;

/// The physical lines of one logical event: `count` consecutive 1-based
/// line numbers starting at `first`, within one file generation.
///
/// A range is never empty, never starts at line 0 and never runs past
/// `u64::MAX`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct LineRange {
    first: u64,
    count: u64,
}

impl LineRange {
    /// The `count` lines starting at line `first`.
    ///
    /// # Errors
    ///
    /// Returns [`ModelError::InvalidLineRange`] if `first` is 0, `count` is
    /// 0, or the last line would be beyond `u64::MAX`.
    pub const fn new(first: u64, count: u64) -> Result<Self, ModelError> {
        if first == 0 || count == 0 || first.checked_add(count - 1).is_none() {
            return Err(ModelError::InvalidLineRange { first, count });
        }
        Ok(Self { first, count })
    }

    /// The first line number.
    pub const fn first(self) -> u64 {
        self.first
    }

    /// The number of lines.
    pub const fn count(self) -> u64 {
        self.count
    }

    /// The last line number.
    pub const fn last(self) -> u64 {
        // Cannot overflow: `new` checked it.
        self.first + (self.count - 1)
    }

    /// Whether line `number` is in the range.
    pub const fn contains(self, number: u64) -> bool {
        self.first <= number && number <= self.last()
    }
}
