use logsy_io::ResolvedEncoding;
use logsy_model::FileGeneration;

use crate::{CheckpointInterval, IndexError, LineIndex};

/// The line index of a followed source's current file generation.
///
/// A [`LineIndex`] describes the bytes of one generation only. When the
/// source is truncated, rotated or replaced (`logsy_io::FollowEvent::Reset`)
/// the index is [`reset`](Self::reset) to the new generation, and every
/// query or append names the generation it expects: one naming an older
/// generation is rejected with [`IndexError::StaleGeneration`], so no line
/// number or offset of a replaced file can be resolved against the new one.
///
/// A clone is a snapshot, as for [`LineIndex`]: cheap, and not changed by later
/// appends.
#[derive(Clone, Debug)]
pub struct FollowedIndex {
    generation: FileGeneration,
    interval: CheckpointInterval,
    index: LineIndex,
}

impl FollowedIndex {
    /// An empty index of `generation` in `encoding`.
    pub fn new(
        generation: FileGeneration,
        interval: CheckpointInterval,
        encoding: ResolvedEncoding,
    ) -> Self {
        Self {
            generation,
            interval,
            index: LineIndex::new(interval, encoding),
        }
    }

    /// The generation the index describes.
    pub fn generation(&self) -> FileGeneration {
        self.generation
    }

    /// The index, if `generation` is the current one.
    ///
    /// # Errors
    ///
    /// Returns [`IndexError::StaleGeneration`] for any other generation.
    pub fn index(&self, generation: FileGeneration) -> Result<&LineIndex, IndexError> {
        self.check(generation)?;
        Ok(&self.index)
    }

    /// Counts the byte order mark of the current generation as indexed.
    /// `logsy_io::FollowedSource` delivers bytes from the content start, so call
    /// it before the first of them is appended; without it, every position
    /// would be too low by the length of the mark.
    pub fn skip_byte_order_mark(&mut self) {
        self.index.skip_byte_order_mark();
    }

    /// Indexes bytes appended to `generation`.
    ///
    /// # Errors
    ///
    /// Returns [`IndexError::StaleGeneration`] for bytes of another
    /// generation (nothing is indexed), and the errors of
    /// [`LineIndex::append`].
    pub fn append(&mut self, generation: FileGeneration, chunk: &[u8]) -> Result<(), IndexError> {
        self.check(generation)?;
        self.index.append(chunk)
    }

    /// Discards the index and starts an empty one for `generation`, which
    /// must be later than the current one.
    ///
    /// # Errors
    ///
    /// Returns [`IndexError::StaleGeneration`] if `generation` is not later;
    /// the index is unchanged.
    pub fn reset(
        &mut self,
        generation: FileGeneration,
        encoding: ResolvedEncoding,
    ) -> Result<(), IndexError> {
        if generation <= self.generation {
            return Err(IndexError::StaleGeneration {
                requested: generation,
                current: self.generation,
            });
        }
        self.generation = generation;
        self.index = LineIndex::new(self.interval, encoding);
        Ok(())
    }

    fn check(&self, generation: FileGeneration) -> Result<(), IndexError> {
        if generation == self.generation {
            Ok(())
        } else {
            Err(IndexError::StaleGeneration {
                requested: generation,
                current: self.generation,
            })
        }
    }
}
