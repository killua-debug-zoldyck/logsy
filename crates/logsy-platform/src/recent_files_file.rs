use std::path::{Path, PathBuf};

use crate::state_file::{ReadTextError, ReplaceError, read_text, replace_text};
use crate::{RecentFiles, RecentFilesError, RecentFilesLimit, RecentFilesProblem};

/// Largest recent-files file that is read or written, in bytes: room for
/// thousands of ordinary paths, while bounding what a damaged file can make
/// Logsy load.
pub const MAX_RECENT_FILE_LEN: usize = 1024 * 1024;

/// What [`load_recent_files`] found.
#[derive(Debug)]
pub struct LoadedRecentFiles {
    /// The list; empty unless it came from the file.
    pub files: RecentFiles,
    /// Where it came from, to tell the user when the stored list is unusable.
    pub origin: RecentFilesOrigin,
}

/// Where a loaded recent-files list came from.
#[derive(Debug)]
pub enum RecentFilesOrigin {
    /// The stored list.
    File,
    /// Nothing is stored yet.
    Missing,
    /// The file exists but cannot be used, for the reason given. It is left
    /// as it is.
    Unusable(RecentFilesError),
}

/// What [`save_recent_files`] did besides saving.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SavedRecentFiles {
    /// Where the unusable file that was there before is kept, if there was
    /// one.
    pub kept_aside: Option<PathBuf>,
    /// Entries of the list that are not in the file, because their path is
    /// not valid Unicode or the file would be too large to load again.
    pub left_out: usize,
}

/// Loads the list stored at `path`, keeping its `limit` most recent files.
/// It never fails: without a usable file the list is empty and
/// [`LoadedRecentFiles::origin`] says why. Nothing is written, and none of
/// the listed paths is touched.
pub fn load_recent_files(path: &Path, limit: RecentFilesLimit) -> LoadedRecentFiles {
    let (files, origin) = match read_recent_files(path, limit) {
        Ok(Some(files)) => (files, RecentFilesOrigin::File),
        Ok(None) => (RecentFiles::new(limit), RecentFilesOrigin::Missing),
        Err(error) => (RecentFiles::new(limit), RecentFilesOrigin::Unusable(error)),
    };
    LoadedRecentFiles { files, origin }
}

/// Saves `files` to `path`, creating its folder if needed.
///
/// The file is replaced whole, as for
/// [`save_settings`](crate::save_settings), so a reader sees the old list or
/// the new one. If two Logsy processes save, the last one wins, whole: the
/// lists are not merged. A file there that is not a usable list (damaged, or
/// written by a newer Logsy) is first copied to `<name>.corrupt-<n>` beside
/// it.
///
/// # Errors
///
/// Returns a [`RecentFilesError`], leaving the file at `path` as it was, if
/// the old file cannot be read or kept aside, or the new one cannot be
/// written. Windows can refuse a replacement while another process makes one.
pub fn save_recent_files(
    path: &Path,
    files: &RecentFiles,
) -> Result<SavedRecentFiles, RecentFilesError> {
    let unusable = match read_recent_files(path, RecentFilesLimit::default()) {
        Ok(_) => false,
        Err(RecentFilesError::Content { .. }) => true,
        // It may be fine: do not replace what could not be looked at.
        Err(other) => return Err(other),
    };
    let (text, left_out) = files.to_text();
    let path = path.to_owned();
    match replace_text(&path, &text, unusable) {
        Ok(kept_aside) => Ok(SavedRecentFiles {
            kept_aside,
            left_out,
        }),
        Err(ReplaceError::KeepAside(source)) => Err(RecentFilesError::KeepAside { path, source }),
        Err(ReplaceError::Write(source)) => Err(RecentFilesError::Write { path, source }),
    }
}

fn read_recent_files(
    path: &Path,
    limit: RecentFilesLimit,
) -> Result<Option<RecentFiles>, RecentFilesError> {
    let content = |problem| RecentFilesError::Content {
        path: path.to_owned(),
        problem,
    };
    match read_text(path, MAX_RECENT_FILE_LEN) {
        Ok(Some(text)) => RecentFiles::parse(&text, limit).map(Some).map_err(content),
        Ok(None) => Ok(None),
        Err(ReadTextError::NotUtf8) => Err(content(RecentFilesProblem::NotUtf8)),
        Err(ReadTextError::Io(source)) => Err(RecentFilesError::Read {
            path: path.to_owned(),
            source,
        }),
    }
}
