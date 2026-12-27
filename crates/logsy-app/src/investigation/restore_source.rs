use logsy_io::{ReadError, ReadLimits};
use logsy_model::CancellationToken;
use logsy_workspace::SavedSource;

use crate::ReopenOutcome;
use crate::history::{KnownFile, open_known};

/// Opens a source of a saved investigation, and decides whether its file is
/// still the one that was saved, as [`reopen_source`](crate::reopen_source)
/// does for a source closed in this session.
///
/// **Ask the user first.** The path comes from a file that may be someone
/// else's, and opening a path on another computer makes Windows sign in there
/// with the user's credentials. `SavedInvestigation::paths` lists the paths
/// with network ones flagged.
///
/// Run one task per source, never on the UI thread: a source that is missing,
/// denied or unreachable then affects only itself.
///
/// # Errors
///
/// Returns the [`ReadError`] if the file is missing, inaccessible or cannot
/// be read, or if the source has no generation left.
pub fn restore_source(
    saved: &SavedSource,
    limits: ReadLimits,
    cancel: &CancellationToken,
) -> Result<ReopenOutcome, ReadError> {
    let known = KnownFile {
        path: &saved.path,
        choice: saved.encoding,
        generation: saved.generation,
        evidence: saved.evidence.as_ref(),
    };
    open_known(&known, limits, cancel)
}
