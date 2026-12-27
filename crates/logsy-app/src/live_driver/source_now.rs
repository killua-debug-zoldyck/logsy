use std::sync::Arc;

use logsy_index::FollowedIndex;
use logsy_io::{PositionedReader, ResetReason};

use crate::FollowView;

/// What is known of an open source at one moment. Everything in it belongs to
/// one file generation. Copying it is cheap, and the copy does not change, so a
/// task can work on it without a lock.
#[derive(Clone, Debug)]
pub struct SourceNow {
    /// The line index, as far as it has come.
    pub index: FollowedIndex,
    /// The file of the index's generation.
    pub reader: Arc<PositionedReader>,
    /// The length of the file.
    pub source_len: u64,
    /// Bytes of it that are indexed.
    pub indexed_bytes: u64,
    /// Lines in the indexed bytes.
    pub line_count: u64,
    /// The newest line, and whether the source can be read now.
    pub live: FollowView,
    /// Why this generation began, if it began while the source was open.
    pub reset: Option<ResetReason>,
    /// Why the last attempt to read it failed, if it did.
    pub problem: Option<String>,
}
