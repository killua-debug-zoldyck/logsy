use std::path::PathBuf;

use crate::SkippedSource;

/// What happened when a folder was opened, so that nothing is left out
/// silently.
#[derive(Debug)]
pub struct FolderReport {
    /// The folder.
    pub folder: PathBuf,
    /// Files that got a tab.
    pub opened: usize,
    /// Files that had one already.
    pub already_open: usize,
    /// Entries that were not opened, each with the reason.
    pub skipped: Vec<SkippedSource>,
    /// Files beyond the limit that the user chose, which were not opened.
    pub over_limit: u64,
    /// Files that were not opened because there is no room for more tabs.
    pub no_room: u64,
}
