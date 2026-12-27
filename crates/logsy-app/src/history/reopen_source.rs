use logsy_io::{IdentityQuality, ReadError, ReadLimits, ResetReason};
use logsy_model::{CancellationToken, FileGeneration};

use crate::history::{KnownFile, open_known};
use crate::{HistoryEntry, OpenedSource, SourceState};

/// How [`reopen_source`] or [`restore_source`](crate::restore_source) ended.
#[derive(Debug)]
pub enum ReopenOutcome {
    /// The file is open.
    Reopened(ReopenedSource),
    /// The token was cancelled; nothing stays open.
    Cancelled,
}

/// A source of this session's history or of a workspace, open again.
#[derive(Debug)]
pub struct ReopenedSource {
    /// The open file. Follow it with `logsy_io::FollowedSource::resume`, so
    /// that it keeps [`generation`](Self::generation).
    pub source: OpenedSource,
    /// The generation it had when it was closed if the file only grew since,
    /// and otherwise the next one: positions of the old one are stale then.
    pub generation: FileGeneration,
    /// Why there is a new generation. [`ResetReason::Reopened`] means that
    /// no evidence of the old file was kept, so Logsy cannot tell.
    pub changed: Option<ResetReason>,
    /// How reliably the file was recognised. `Degraded`, as on a network
    /// share, is shown to the user. `None` without evidence.
    pub quality: Option<IdentityQuality>,
}

/// Opens the file of a closed source again and decides whether it is still
/// the one that was closed.
///
/// Run it as a task, never on the UI thread: opening can block on a slow
/// share. `cancel` is checked before and after opening. Tell the history and
/// the bookmarks about the result with
/// [`SessionHistory::reopened`](crate::SessionHistory::reopened) and
/// [`Bookmarks::open_source`](crate::Bookmarks::open_source).
///
/// # Errors
///
/// Returns the [`ReadError`] if the file is missing, inaccessible or cannot
/// be read, or if the source has no generation left.
pub fn reopen_source(
    entry: &HistoryEntry,
    limits: ReadLimits,
    cancel: &CancellationToken,
) -> Result<ReopenOutcome, ReadError> {
    let evidence = match &entry.state {
        SourceState::Closed { evidence } => evidence.as_ref(),
        SourceState::Open => None,
    };
    let known = KnownFile {
        path: &entry.path,
        choice: entry.choice,
        generation: entry.generation,
        evidence,
    };
    open_known(&known, limits, cancel)
}
