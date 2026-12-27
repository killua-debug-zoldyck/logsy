/// Identifies one source the user has opened for the lifetime of a session.
///
/// A source keeps its `SourceId` across file generations: rotation or
/// truncation changes the [`FileGeneration`](crate::FileGeneration), not the
/// source. The identifier is opaque; uniqueness is the responsibility of the
/// component that assigns it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SourceId(u64);

impl SourceId {
    /// Wraps a raw identifier assigned by the component that opens sources.
    pub const fn from_raw(raw: u64) -> Self {
        Self(raw)
    }

    /// Returns the raw identifier.
    pub const fn get(self) -> u64 {
        self.0
    }
}
