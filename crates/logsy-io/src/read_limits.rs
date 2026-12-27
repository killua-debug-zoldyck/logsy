use crate::ReadError;

/// Default largest single read, in bytes.
///
/// Provisional: 1 MiB keeps one read short enough to check for cancellation
/// between reads (ADR 0002) while amortising per-call overhead. The
/// benchmarks must confirm or replace it.
pub const DEFAULT_MAX_READ_LEN: usize = 1024 * 1024;

/// Largest value [`ReadLimits::new`] accepts, in bytes.
///
/// A guard against configuration mistakes, not a tuning value: a single
/// 256 MiB read is already far beyond any expected buffer.
pub const MAX_READ_LEN_CEILING: usize = 256 * 1024 * 1024;

const _: () = assert!(DEFAULT_MAX_READ_LEN <= MAX_READ_LEN_CEILING);

/// Bounds on a single read, so that no request, however large the file or
/// span, can make the reader allocate or block without limit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReadLimits {
    max_read_len: usize,
}

impl ReadLimits {
    /// Limits single reads to `max_read_len` bytes.
    ///
    /// # Errors
    ///
    /// Returns [`ReadError::InvalidReadLimit`] if `max_read_len` is zero or
    /// greater than [`MAX_READ_LEN_CEILING`].
    pub const fn new(max_read_len: usize) -> Result<Self, ReadError> {
        if max_read_len == 0 || max_read_len > MAX_READ_LEN_CEILING {
            Err(ReadError::InvalidReadLimit {
                requested: max_read_len,
                ceiling: MAX_READ_LEN_CEILING,
            })
        } else {
            Ok(Self { max_read_len })
        }
    }

    /// The largest number of bytes one read may request.
    pub const fn max_read_len(self) -> usize {
        self.max_read_len
    }

    /// Checks a requested read length, returning it as a `usize`.
    pub(crate) fn check(self, requested: u64) -> Result<usize, ReadError> {
        match usize::try_from(requested) {
            Ok(len) if len <= self.max_read_len => Ok(len),
            _ => Err(ReadError::ReadTooLarge {
                requested,
                limit: self.max_read_len,
            }),
        }
    }
}

impl Default for ReadLimits {
    fn default() -> Self {
        Self {
            max_read_len: DEFAULT_MAX_READ_LEN,
        }
    }
}
