use logsy_model::{ByteOffset, EventRef, FileGeneration, SourceId};

/// Where a physical line is in one file generation of one source: the
/// position that bookmarks, go-to and scroll anchors share. It holds no log
/// text and no display position.
///
/// Ordered by source, then generation, then line.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct LinePosition {
    /// The source.
    pub source: SourceId,
    /// The file generation the line number and offset belong to.
    pub generation: FileGeneration,
    /// The 1-based physical line number.
    pub line: u64,
    /// The byte offset of the line's start.
    pub offset: ByteOffset,
}

/// The first line of a logical event: where a timeline entry, a search in
/// fields or a chart leads to in the raw log.
impl From<EventRef> for LinePosition {
    fn from(event: EventRef) -> Self {
        let provenance = event.provenance();
        Self {
            source: provenance.source(),
            generation: provenance.generation(),
            line: event.lines().first(),
            offset: event.span().start(),
        }
    }
}
