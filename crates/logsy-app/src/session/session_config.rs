use std::num::NonZeroUsize;

use logsy_io::ReadLimits;

use crate::{BookmarkLimit, OrchestratorConfig, TabLimit};

/// Limits of a [`Session`](crate::Session).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SessionConfig {
    /// The most open tabs, and so the most open files.
    pub tabs: TabLimit,
    /// Bounds of each read from a source.
    pub reads: ReadLimits,
    /// The threads that open files. They do nothing else, so files that do
    /// not answer cannot hold up reading the others.
    pub workers: OrchestratorConfig,
    /// The most bookmarks, over every source, stale ones included.
    pub bookmarks: BookmarkLimit,
    /// The most files a folder opens unless the user enters another number
    /// when opening it. `None` means as many as there can be tabs.
    pub folder_files: Option<NonZeroUsize>,
}
