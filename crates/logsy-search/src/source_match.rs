use logsy_model::SourceId;

use crate::SearchMatch;

/// A match together with the source it was found in. Ordered by source, then
/// by position in the source: the canonical result order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SourceMatch {
    /// The source searched.
    pub source: SourceId,
    /// Where in that source.
    pub found: SearchMatch,
}
