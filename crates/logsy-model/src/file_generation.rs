use crate::ModelError;

/// One identity of a source over time.
///
/// Rotation, replacement or truncation starts a new generation. Generations of
/// one source are totally ordered: a later generation compares greater. Line
/// numbers and byte offsets are only meaningful within one generation.
///
/// `u32` allows about four billion generations per source, far beyond any
/// realistic number of rotations in one session; exhaustion is reported as
/// [`ModelError::GenerationOverflow`] rather than wrapping, because a wrapped
/// generation would make stale evidence look current.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct FileGeneration(u32);

impl FileGeneration {
    /// The generation of a source when it is first opened.
    pub const FIRST: Self = Self(0);

    /// Wraps a raw generation number, for example one restored from storage.
    pub const fn from_raw(raw: u32) -> Self {
        Self(raw)
    }

    /// Returns the raw generation number.
    pub const fn get(self) -> u32 {
        self.0
    }

    /// Returns the generation that follows this one.
    ///
    /// # Errors
    ///
    /// Returns [`ModelError::GenerationOverflow`] if this is the last
    /// representable generation.
    pub const fn checked_next(self) -> Result<Self, ModelError> {
        match self.0.checked_add(1) {
            Some(next) => Ok(Self(next)),
            None => Err(ModelError::GenerationOverflow),
        }
    }
}
