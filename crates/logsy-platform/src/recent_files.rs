use std::io;
use std::path::{Path, PathBuf};

use logsy_document::{DocumentWriter, SCHEMA_VERSION_KEY, Section, read_document};

use crate::recent_files_error::RecentFilesProblem;
use crate::{MAX_RECENT_FILE_LEN, MAX_RECENT_FILES_CEILING, RecentFilesLimit};

/// The recent-files schema version this Logsy reads and writes.
pub const RECENT_FILES_SCHEMA_VERSION: u32 = 1;

const FILES: &str = "files";
const PATH: &str = "path";

/// The files the user opened last, the most recent first.
///
/// It is application state, not a preference: it has its own file and is
/// never part of the settings or of a workspace. It holds paths only, and
/// nothing here opens or looks at any of them.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RecentFiles {
    limit: RecentFilesLimit,
    /// Absolute paths, most recent first, no two the same but for case.
    paths: Vec<PathBuf>,
}

impl RecentFiles {
    /// An empty list of at most `limit` files.
    pub fn new(limit: RecentFilesLimit) -> Self {
        Self {
            limit,
            paths: Vec::new(),
        }
    }

    /// Records that the file at `path` was used now: it becomes the first
    /// entry, once, and at the limit the oldest one leaves. The path is made
    /// absolute without looking at the disk. Letter case is ignored for ASCII
    /// letters only, so a path that differs in the case of another letter is
    /// a second entry.
    ///
    /// # Errors
    ///
    /// Returns the operating system error for a path that cannot be made
    /// absolute, such as an empty one.
    pub fn used(&mut self, path: &Path) -> io::Result<()> {
        let path = std::path::absolute(path)?;
        self.paths.retain(|listed| !is_same(listed, &path));
        self.paths.insert(0, path);
        self.paths.truncate(self.limit.get());
        Ok(())
    }

    /// Removes `path` from the list; `false` if it is not there.
    pub fn remove(&mut self, path: &Path) -> bool {
        let before = self.paths.len();
        self.paths.retain(|listed| !is_same(listed, path));
        self.paths.len() < before
    }

    /// Removes every entry.
    pub fn clear(&mut self) {
        self.paths.clear();
    }

    /// The paths, most recent first.
    pub fn iter(&self) -> impl Iterator<Item = &Path> {
        self.paths.iter().map(PathBuf::as_path)
    }

    /// Parses a stored list and keeps its first `limit` files.
    pub(crate) fn parse(text: &str, limit: RecentFilesLimit) -> Result<Self, RecentFilesProblem> {
        read_document(
            text,
            MAX_RECENT_FILE_LEN,
            RECENT_FILES_SCHEMA_VERSION,
            |root| {
                root.reject_unknown_keys(&[SCHEMA_VERSION_KEY, FILES])?;
                let (entries, span) = root.tables(FILES)?;
                if entries.len() > MAX_RECENT_FILES_CEILING {
                    return Err(RecentFilesProblem::TooMany {
                        location: root.locate(FILES, span),
                        max: MAX_RECENT_FILES_CEILING,
                    });
                }
                let mut files = Self::new(limit);
                for entry in &entries {
                    let path = read_path(entry)?;
                    if !files.paths.iter().any(|listed| is_same(listed, &path)) {
                        files.paths.push(path);
                    }
                }
                files.paths.truncate(limit.get());
                Ok(files)
            },
        )
    }

    /// The text of the stored list and how many entries it leaves out: those
    /// that are not valid Unicode, which TOML cannot hold, and the oldest
    /// ones if the text would be too long to load again.
    pub(crate) fn to_text(&self) -> (String, usize) {
        let mut paths: Vec<_> = self.iter().filter_map(Path::to_str).collect();
        loop {
            let text = write_paths(&paths);
            if text.len() <= MAX_RECENT_FILE_LEN {
                return (text, self.paths.len() - paths.len());
            }
            // An empty list always fits, so this ends.
            paths.pop();
        }
    }
}

fn write_paths(paths: &[&str]) -> String {
    let mut document = DocumentWriter::new(RECENT_FILES_SCHEMA_VERSION);
    for path in paths {
        document.array_item(FILES);
        document.string(PATH, path);
    }
    document.finish()
}

fn read_path(entry: &Section<'_, '_>) -> Result<PathBuf, RecentFilesProblem> {
    entry.reject_unknown_keys(&[PATH])?;
    let path = entry.required_string(PATH)?;
    if !Path::new(path.value).is_absolute() || path.value.contains('\0') {
        return Err(RecentFilesProblem::NotAFullPath {
            location: entry.locate(PATH, Some(path.span)),
        });
    }
    Ok(PathBuf::from(path.value))
}

fn is_same(a: &Path, b: &Path) -> bool {
    a.as_os_str().eq_ignore_ascii_case(b.as_os_str())
}
