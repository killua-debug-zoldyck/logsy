/// A 64-bit position in the original, undecoded bytes of one file generation.
///
/// Offsets are always 64-bit so that files larger than 4 GiB are addressed
/// without truncation, on every target.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ByteOffset(u64);

impl ByteOffset {
    /// Wraps a byte position.
    pub const fn new(offset: u64) -> Self {
        Self(offset)
    }

    /// Returns the byte position.
    pub const fn get(self) -> u64 {
        self.0
    }
}
