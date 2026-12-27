use std::path::PathBuf;
use std::sync::Arc;

use logsy_index::CheckpointInterval;
use logsy_io::{EncodingChoice, PositionedReader};
use logsy_model::{FileGeneration, SourceId};
use logsy_platform::DirectoryChange;

/// A source to follow.
#[derive(Clone, Debug)]
pub(super) struct NewSource {
    pub(super) source: SourceId,
    pub(super) reader: Arc<PositionedReader>,
    pub(super) choice: EncodingChoice,
    pub(super) generation: FileGeneration,
    pub(super) interval: CheckpointInterval,
}

/// What the driver thread is asked to do.
#[derive(Debug)]
pub(super) enum Command {
    Add(Box<NewSource>),
    Remove(SourceId),
    Retry(SourceId),
    /// Windows noticed a change in a watched folder. A hint: when one is lost,
    /// polling still finds the change.
    FolderChanged(Arc<PathBuf>, DirectoryChange),
    /// Wakes the thread so that it sees that it has to stop.
    Wake,
}
