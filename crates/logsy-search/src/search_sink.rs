use std::ops::ControlFlow;

use crate::SearchMatch;

/// How far a search has got.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SearchProgress {
    /// Bytes from the start of the source that have been searched.
    pub searched_bytes: u64,
    /// The source length being searched (its length when the search started).
    pub total_bytes: u64,
    /// Matches found so far.
    pub matches: u64,
}

/// Receives what a search finds, as it finds it.
///
/// Any `FnMut(SearchMatch) -> ControlFlow<()>` closure is a sink that ignores
/// progress.
pub trait SearchSink {
    /// A match, in source order. Return `Break` to stop the search.
    fn on_match(&mut self, found: SearchMatch) -> ControlFlow<()>;

    /// Progress, reported about once per read chunk; `searched_bytes` only
    /// grows. The default ignores it.
    fn on_progress(&mut self, progress: SearchProgress) {
        let _ = progress;
    }
}

impl<F: FnMut(SearchMatch) -> ControlFlow<()>> SearchSink for F {
    fn on_match(&mut self, found: SearchMatch) -> ControlFlow<()> {
        self(found)
    }
}
