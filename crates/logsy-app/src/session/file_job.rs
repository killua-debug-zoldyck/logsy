use std::path::{Path, PathBuf};
use std::sync::Arc;

use logsy_io::{
    EncodingChoice, PositionedReader, ReadError, ReadLimits, SourceEvidence, detect_source_encoding,
};
use logsy_model::{CancellationToken, FileGeneration, SourceId};
use logsy_platform::WalkOptions;
use logsy_workspace::SavedInvestigation;

use crate::{
    FolderOutcome, FolderSources, HistoryEntry, OpenedSource, Progress, ReopenOutcome,
    ReopenedSource, RestoredBookmark, open_folder, reopen_source, restore_bookmarks,
    restore_source,
};

/// One thing to do with one source's file, off the UI thread.
pub(super) enum FileJob {
    /// Open a file, or the files of a folder.
    Open {
        path: PathBuf,
        choice: EncodingChoice,
        limits: ReadLimits,
        /// The most files to open of a folder.
        room: usize,
        /// Which of them, if `path` was chosen as a folder.
        walk: Option<WalkOptions>,
    },
    /// Open a source of the history again.
    Reopen {
        entry: HistoryEntry,
        limits: ReadLimits,
    },
    /// Open a source of a saved investigation.
    Restore {
        investigation: Arc<SavedInvestigation>,
        place: usize,
        source: SourceId,
        limits: ReadLimits,
    },
    /// Remember what a closed file was, to recognise it.
    TakeEvidence { reader: Arc<PositionedReader> },
}

/// What a [`FileJob`] found.
pub(super) enum FileAnswer {
    File {
        file: ReopenedSource,
        /// The bookmarks of a restored source, compared with the file.
        bookmarks: Option<Vec<RestoredBookmark>>,
    },
    Folder(FolderSources),
    /// `None` if the file could not be read any more. Opened again, it then
    /// counts as another file.
    Evidence(Option<SourceEvidence>),
    Failed(String),
    Cancelled,
}

/// Runs `job`, and tells `on_progress` how far opening a folder is. Whatever it
/// opened is closed again if `cancel` was cancelled.
pub(super) fn run(
    job: FileJob,
    cancel: &CancellationToken,
    on_progress: &dyn Fn(Progress),
) -> FileAnswer {
    let answer = match job {
        FileJob::Open {
            path,
            choice,
            limits,
            room,
            walk,
        } => {
            // A path chosen as a folder that is none is an error.
            if walk.is_some() || path.is_dir() {
                let options = walk.unwrap_or_default().limited_to(room);
                open_files_of(&path, &options, limits, cancel, on_progress)
            } else {
                open_file(&path, choice, limits)
            }
        }
        FileJob::Reopen { entry, limits } => reopened(reopen_source(&entry, limits, cancel)),
        FileJob::Restore {
            investigation,
            place,
            source,
            limits,
        } => restore(&investigation, place, source, limits, cancel),
        FileJob::TakeEvidence { reader } => {
            return FileAnswer::Evidence(SourceEvidence::of(&reader).ok());
        }
    };
    // The file is closed here then: closing it on the UI thread could block.
    if cancel.is_cancelled() {
        FileAnswer::Cancelled
    } else {
        answer
    }
}

fn open_file(path: &Path, choice: EncodingChoice, limits: ReadLimits) -> FileAnswer {
    let opened = PositionedReader::open(path, limits).and_then(|reader| {
        let encoding = detect_source_encoding(&reader, choice)?;
        Ok(OpenedSource { reader, encoding })
    });
    match opened {
        Ok(source) => FileAnswer::File {
            file: first_time(source),
            bookmarks: None,
        },
        Err(error) => FileAnswer::Failed(error.to_string()),
    }
}

fn open_files_of(
    folder: &Path,
    options: &WalkOptions,
    limits: ReadLimits,
    cancel: &CancellationToken,
    on_progress: &dyn Fn(Progress),
) -> FileAnswer {
    match open_folder(folder, options, limits, cancel, on_progress) {
        Ok(FolderOutcome::Completed(sources)) => FileAnswer::Folder(sources),
        Ok(FolderOutcome::Cancelled) => FileAnswer::Cancelled,
        Err(error) => FileAnswer::Failed(error.to_string()),
    }
}

fn restore(
    investigation: &SavedInvestigation,
    place: usize,
    source: SourceId,
    limits: ReadLimits,
    cancel: &CancellationToken,
) -> FileAnswer {
    let Some(saved) = investigation.sources.get(place) else {
        return FileAnswer::Failed("the investigation has no such source".to_owned());
    };
    let file = match restore_source(saved, limits, cancel) {
        Ok(ReopenOutcome::Reopened(file)) => file,
        Ok(ReopenOutcome::Cancelled) => return FileAnswer::Cancelled,
        Err(error) => return FileAnswer::Failed(error.to_string()),
    };
    match restore_bookmarks(investigation, place, source, Some(&file), cancel) {
        Ok(Some(bookmarks)) => FileAnswer::File {
            file,
            bookmarks: Some(bookmarks),
        },
        Ok(None) => FileAnswer::Cancelled,
        Err(error) => FileAnswer::Failed(error.to_string()),
    }
}

fn reopened(outcome: Result<ReopenOutcome, ReadError>) -> FileAnswer {
    match outcome {
        Ok(ReopenOutcome::Reopened(file)) => FileAnswer::File {
            file,
            bookmarks: None,
        },
        Ok(ReopenOutcome::Cancelled) => FileAnswer::Cancelled,
        Err(error) => FileAnswer::Failed(error.to_string()),
    }
}

/// A source that was not open before.
pub(super) fn first_time(source: OpenedSource) -> ReopenedSource {
    ReopenedSource {
        source,
        generation: FileGeneration::FIRST,
        changed: None,
        quality: None,
    }
}
