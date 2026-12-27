//! Opening a folder's files as independent sources.

mod folder_outcome;
mod open_folder;

pub use folder_outcome::{FolderOutcome, FolderSources, OpenedSource, SkipCause, SkippedSource};
pub use open_folder::open_folder;
