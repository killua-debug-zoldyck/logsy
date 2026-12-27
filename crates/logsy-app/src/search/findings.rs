use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use logsy_search::{Highlighter, ResultCap, SearchResults};

/// Where a search puts what it finds, and where the window reads it.
///
/// It is shared instead of sent in parts through the queue of updates. The
/// memory is bounded by the result cap either way, but a window that is
/// minimized draws nothing and so would not empty the queue, and the search
/// would wait for it.
///
/// The lock is held for one batch of matches or for what one frame needs, and
/// never while a file is read.
#[derive(Debug)]
pub(crate) struct Findings(Mutex<Found>);

/// What was found so far.
#[derive(Debug)]
pub(super) struct Found {
    pub(super) results: SearchResults,
    /// Bytes from the start of the file that were searched.
    pub(super) searched_bytes: u64,
    /// Bytes that the search covers: the length of the file when it began.
    pub(super) total_bytes: u64,
    /// Finds the same in text that is on screen. `None` until the pattern is
    /// compiled.
    pub(super) marker: Option<Arc<Highlighter>>,
}

impl Findings {
    pub(crate) fn new(cap: ResultCap, total_bytes: u64) -> Self {
        Self(Mutex::new(Found {
            results: SearchResults::new(cap),
            searched_bytes: 0,
            total_bytes,
            marker: None,
        }))
    }

    pub(super) fn lock(&self) -> MutexGuard<'_, Found> {
        // A panic in the search task is reported as its outcome; what it found
        // before is whole, since matches are added one by one.
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}
