use crate::IndexError;

/// Default number of lines between checkpoints.
///
/// Provisional until a benchmark chooses it. With
/// 1024, a 10 GB log of about 50 million lines needs about 400 KB of
/// checkpoints, against the 250 MB reader target, and go-to-line scans at most
/// 1023 lines past a checkpoint: about 200 KB at 200 bytes per line.
pub const DEFAULT_CHECKPOINT_INTERVAL: u64 = 1024;

/// Largest accepted interval; a guard against configuration mistakes, since
/// go-to-line cost grows with the interval.
pub const MAX_CHECKPOINT_INTERVAL: u64 = 1 << 20;

/// How many lines lie between two checkpoints of a [`LineIndex`](crate::LineIndex).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CheckpointInterval(u64);

impl CheckpointInterval {
    /// A checkpoint every `lines` lines.
    ///
    /// # Errors
    ///
    /// Returns [`IndexError::InvalidCheckpointInterval`] if `lines` is zero or
    /// greater than [`MAX_CHECKPOINT_INTERVAL`].
    pub const fn new(lines: u64) -> Result<Self, IndexError> {
        if lines == 0 || lines > MAX_CHECKPOINT_INTERVAL {
            Err(IndexError::InvalidCheckpointInterval {
                requested: lines,
                max: MAX_CHECKPOINT_INTERVAL,
            })
        } else {
            Ok(Self(lines))
        }
    }

    /// The number of lines between checkpoints.
    pub const fn get(self) -> u64 {
        self.0
    }
}

impl Default for CheckpointInterval {
    fn default() -> Self {
        Self(DEFAULT_CHECKPOINT_INTERVAL)
    }
}
