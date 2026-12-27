use logsy_io::ResolvedEncoding;
use logsy_model::{ByteOffset, FileGeneration, SourceId};

use crate::SelectionError;

/// Selected text of one file generation of one source: the end where the
/// selection began (the anchor) and the end that moves (the active end), in
/// either order.
///
/// Both ends are source byte offsets, never display columns, so scrolling,
/// wrapping or a font change cannot alter what is selected. An end stands
/// before the character that contains its byte.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Selection {
    source: SourceId,
    generation: FileGeneration,
    anchor: ByteOffset,
    active: ByteOffset,
}

impl Selection {
    /// Text from `anchor` to `active`; empty if they are equal.
    pub const fn new(
        source: SourceId,
        generation: FileGeneration,
        anchor: ByteOffset,
        active: ByteOffset,
    ) -> Self {
        Self {
            source,
            generation,
            anchor,
            active,
        }
    }

    /// The whole source as it is now, `len` bytes long, without its byte
    /// order mark. It needs no line index. What is appended later is not
    /// part of it.
    pub fn all(
        source: SourceId,
        generation: FileGeneration,
        encoding: ResolvedEncoding,
        len: u64,
    ) -> Self {
        let start = encoding.content_start;
        let end = ByteOffset::new(len).max(start);
        Self::new(source, generation, start, end)
    }

    /// Moves the active end to `active` in `generation`.
    ///
    /// # Errors
    ///
    /// Returns [`SelectionError::StaleGeneration`] if the selection is of
    /// another generation; it is unchanged.
    pub fn extend_to(
        &mut self,
        generation: FileGeneration,
        active: ByteOffset,
    ) -> Result<(), SelectionError> {
        self.check(generation)?;
        self.active = active;
        Ok(())
    }

    /// The source.
    pub const fn source(&self) -> SourceId {
        self.source
    }

    /// The file generation the offsets belong to.
    pub const fn generation(&self) -> FileGeneration {
        self.generation
    }

    /// The end where the selection began.
    pub const fn anchor(&self) -> ByteOffset {
        self.anchor
    }

    /// The end that moves.
    pub const fn active(&self) -> ByteOffset {
        self.active
    }

    /// The first selected byte, whichever end it is.
    pub fn start(&self) -> ByteOffset {
        self.anchor.min(self.active)
    }

    /// The byte after the last selected one, whichever end it is.
    pub fn end(&self) -> ByteOffset {
        self.anchor.max(self.active)
    }

    /// Whether nothing is selected.
    pub fn is_empty(&self) -> bool {
        self.anchor == self.active
    }

    /// Refuses a `current` generation that is not this selection's.
    pub(crate) fn check(&self, current: FileGeneration) -> Result<(), SelectionError> {
        if current == self.generation {
            Ok(())
        } else {
            Err(SelectionError::StaleGeneration {
                given: self.generation,
                current,
            })
        }
    }
}
