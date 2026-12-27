use crate::{ByteOffset, ModelError};

/// A half-open byte range `[start, end)` in one file generation.
///
/// The invariant `start <= end` holds for every value of this type, so
/// [`len`](Self::len) never underflows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ByteSpan {
    start: ByteOffset,
    end: ByteOffset,
}

impl ByteSpan {
    /// Creates the span `[start, end)`.
    ///
    /// # Errors
    ///
    /// Returns [`ModelError::InvalidSpan`] if `start` is after `end`.
    pub const fn new(start: ByteOffset, end: ByteOffset) -> Result<Self, ModelError> {
        if start.get() <= end.get() {
            Ok(Self { start, end })
        } else {
            Err(ModelError::InvalidSpan { start, end })
        }
    }

    /// The first byte in the span.
    pub const fn start(self) -> ByteOffset {
        self.start
    }

    /// The first byte after the span.
    pub const fn end(self) -> ByteOffset {
        self.end
    }

    /// The number of bytes in the span.
    pub const fn len(self) -> u64 {
        // Cannot underflow: `new` guarantees start <= end.
        self.end.get() - self.start.get()
    }

    /// Whether the span covers no bytes.
    pub const fn is_empty(self) -> bool {
        self.start.get() == self.end.get()
    }

    /// Whether `offset` lies within `[start, end)`.
    pub const fn contains(self, offset: ByteOffset) -> bool {
        self.start.get() <= offset.get() && offset.get() < self.end.get()
    }
}
