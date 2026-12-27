use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use logsy_model::CancellationToken;

use crate::{OpenFailure, WalkError, WalkOptions};

/// The files found by [`walk_directory`] and what was left out.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WalkListing {
    /// The matching files up to the file limit, sorted by path.
    pub files: Vec<PathBuf>,
    /// Entries that were not walked, with the reason, so that nothing is
    /// left out silently.
    pub skipped: Vec<SkippedEntry>,
    /// Matching files beyond the file limit: counted, not returned.
    pub files_over_limit: u64,
    /// Whether the walk was cancelled. The listing then holds only what was
    /// found before, and more files may match.
    pub cancelled: bool,
}

/// An entry the walk did not enter or return.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SkippedEntry {
    /// The entry.
    pub path: PathBuf,
    /// Why it was skipped.
    pub reason: SkipReason,
}

/// Why an entry was skipped.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[non_exhaustive]
pub enum SkipReason {
    /// A symbolic link or junction (a name-surrogate reparse point). Walks
    /// never follow them, so they can neither loop nor leave the chosen
    /// folder; open the target directly to include it.
    ReparsePoint,
    /// The user may not list the folder.
    AccessDenied,
    /// The entry could not be read for another reason, for example because
    /// it was deleted during the walk.
    Unreadable(io::ErrorKind),
}

/// Lists the files under `root` that `options` selects.
///
/// Folders are visited in name order, depth first, so which files are
/// returned when the file limit is reached is the same every time. The walk
/// then goes on only to count the files beyond it, so the caller can say how
/// many were left out; `cancel`, checked before every folder and entry, stops
/// it at any point.
/// Symbolic links and junctions are reported and never followed (the root
/// itself is walked even if it is one, because the user chose it). A folder
/// that cannot be listed is reported and the walk continues. Paths longer
/// than `MAX_PATH` work: the standard library passes them to Windows in
/// extended-length form.
///
/// # Errors
///
/// Returns [`WalkError::Root`] if `root` cannot be listed and
/// [`WalkError::NotAFolder`] if it is a file.
pub fn walk_directory(
    root: &Path,
    options: &WalkOptions,
    cancel: &CancellationToken,
) -> Result<WalkListing, WalkError> {
    walk_directory_reporting(root, options, cancel, |_| {})
}

/// Like [`walk_directory`], and tells `on_found` after each folder how many
/// matching files were found so far, those beyond the limit included.
///
/// # Errors
///
/// As [`walk_directory`].
pub fn walk_directory_reporting(
    root: &Path,
    options: &WalkOptions,
    cancel: &CancellationToken,
    mut on_found: impl FnMut(u64),
) -> Result<WalkListing, WalkError> {
    let root_error = |source: io::Error| WalkError::Root {
        path: root.to_owned(),
        reason: OpenFailure::classify_folder(&source),
        source,
    };
    if !fs::metadata(root).map_err(root_error)?.is_dir() {
        return Err(WalkError::NotAFolder {
            path: root.to_owned(),
        });
    }
    let first = fs::read_dir(root).map_err(root_error)?;
    let mut listing = WalkListing::default();
    let mut pending = vec![(root.to_owned(), Some(first))];
    while let Some((folder, opened)) = pending.pop() {
        let entries = match opened.map_or_else(|| fs::read_dir(&folder), Ok) {
            Ok(entries) => entries,
            Err(error) => {
                skip(&mut listing, folder, &error);
                continue;
            }
        };
        let mut subfolders = Vec::new();
        for entry in sorted_entries(entries, &folder, &mut listing, cancel) {
            let (path, name, kind) = entry;
            if kind.is_symlink() {
                listing.skipped.push(SkippedEntry {
                    path,
                    reason: SkipReason::ReparsePoint,
                });
            } else if kind.is_dir() {
                if options.wants_folder(&name) {
                    subfolders.push(path);
                }
            } else if options.wants_file(&name) {
                if listing.files.len() == options.max_files() {
                    listing.files_over_limit += 1;
                } else {
                    listing.files.push(path);
                }
            }
        }
        if cancel.is_cancelled() {
            listing.cancelled = true;
            break;
        }
        on_found(listing.files.len() as u64 + listing.files_over_limit);
        // Reversed so that the first folder by name is walked next.
        pending.extend(subfolders.into_iter().rev().map(|path| (path, None)));
    }
    listing.files.sort();
    Ok(listing)
}

/// The readable entries of one folder, sorted by name; unreadable ones are
/// recorded as skipped. Stops early when cancelled.
fn sorted_entries(
    entries: fs::ReadDir,
    folder: &Path,
    listing: &mut WalkListing,
    cancel: &CancellationToken,
) -> Vec<(PathBuf, String, fs::FileType)> {
    let mut found = Vec::new();
    for entry in entries {
        if cancel.is_cancelled() {
            return Vec::new();
        }
        let result =
            entry.and_then(|entry| Ok((entry.path(), entry.file_name(), entry.file_type()?)));
        match result {
            Ok((path, name, kind)) => found.push((path, name.to_string_lossy().into_owned(), kind)),
            Err(error) => skip(listing, folder.to_owned(), &error),
        }
    }
    found.sort_by(|left, right| left.0.cmp(&right.0));
    found
}

fn skip(listing: &mut WalkListing, path: PathBuf, error: &io::Error) {
    let reason = match OpenFailure::classify_folder(error) {
        OpenFailure::AccessDenied => SkipReason::AccessDenied,
        _ => SkipReason::Unreadable(error.kind()),
    };
    listing.skipped.push(SkippedEntry { path, reason });
}
