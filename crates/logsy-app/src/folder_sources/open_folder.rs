use std::path::{Path, PathBuf};

use logsy_io::{EncodingChoice, PositionedReader, ReadError, ReadLimits, detect_source_encoding};
use logsy_model::CancellationToken;
use logsy_platform::{WalkError, WalkOptions, walk_directory_reporting};

use crate::{FolderOutcome, FolderSources, OpenedSource, Progress, SkipCause, SkippedSource};

/// Opens every file under `root` that `options` selects as an independent
/// read-only source, with its encoding detected.
///
/// This opens sources for **reading**; searching a folder is
/// `logsy_search::search_sources`. Both choose their files with
/// [`walk_directory`](logsy_platform::walk_directory), so masks, recursion (off in the default options), the
/// file limit, long paths and reparse points behave the same.
///
/// A file that cannot be opened, or that vanished since the walk, is reported
/// in [`FolderSources::skipped`] and does not stop the others. Files beyond
/// the limit are counted in [`FolderSources::files_over_limit`].
///
/// Run it as an orchestrated task, never on the UI thread: it lists folders
/// and opens files, which can block on a slow share. `on_progress` receives
/// the files found so far, without a total, and then the files handled so far
/// after each one, with it. `cancel` is checked before
/// every folder entry and every file. A cancelled call closes what it opened.
///
/// # Errors
///
/// Returns a [`WalkError`] if `root` cannot be listed or is not a folder.
pub fn open_folder(
    root: &Path,
    options: &WalkOptions,
    limits: ReadLimits,
    cancel: &CancellationToken,
    mut on_progress: impl FnMut(Progress),
) -> Result<FolderOutcome, WalkError> {
    let listing = walk_directory_reporting(root, options, cancel, |found| {
        on_progress(Progress {
            completed: found,
            total: None,
        });
    })?;
    if listing.cancelled {
        return Ok(FolderOutcome::Cancelled);
    }
    let total = listing.files.len() as u64;
    let mut opened = FolderSources {
        sources: Vec::with_capacity(listing.files.len()),
        skipped: listing
            .skipped
            .into_iter()
            .map(|entry| SkippedSource {
                path: entry.path,
                cause: SkipCause::Walk(entry.reason),
            })
            .collect(),
        files_over_limit: listing.files_over_limit,
    };
    for (path, completed) in listing.files.into_iter().zip(1..) {
        if cancel.is_cancelled() {
            return Ok(FolderOutcome::Cancelled);
        }
        match open_source(&path, limits) {
            Ok(source) => opened.sources.push(source),
            Err(error) => opened.skipped.push(unopened(path, error)),
        }
        on_progress(Progress {
            completed,
            total: Some(total),
        });
    }
    Ok(FolderOutcome::Completed(opened))
}

fn open_source(path: &Path, limits: ReadLimits) -> Result<OpenedSource, ReadError> {
    let reader = PositionedReader::open(path, limits)?;
    let encoding = detect_source_encoding(&reader, EncodingChoice::Detect)?;
    Ok(OpenedSource { reader, encoding })
}

fn unopened(path: PathBuf, error: ReadError) -> SkippedSource {
    SkippedSource {
        path,
        cause: SkipCause::Open(error),
    }
}
