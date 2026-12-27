use logsy_index::FollowedIndex;
use logsy_io::PositionedReader;
use logsy_model::{FileGeneration, SourceId};

/// A source as a view shows it: what to read, its line index, and the file
/// generation the request is about.
#[derive(Clone, Copy, Debug)]
pub struct IndexedSource<'a> {
    /// The source.
    pub source: SourceId,
    /// The generation the view showed when the user asked. If the index has
    /// moved on since, the request is refused as stale instead of being
    /// answered about another file.
    pub generation: FileGeneration,
    /// The line index, complete or still growing.
    pub index: &'a FollowedIndex,
    /// The reader of the index's generation.
    pub reader: &'a PositionedReader,
}
