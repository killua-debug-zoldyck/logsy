use std::fmt;
use std::path::PathBuf;

use logsy_io::{PositionedReader, ReadError, ResolvedEncoding};
use logsy_platform::SkipReason;

/// One file of a folder, open for reading.
///
/// It holds its own read-only handle, which never blocks the file's writer
/// and is independent of every other source. Whoever keeps the source gives
/// it its `SourceId`.
#[derive(Debug)]
pub struct OpenedSource {
    /// The open file; its path is [`PositionedReader::path`].
    pub reader: PositionedReader,
    /// The encoding detected from its first bytes.
    pub encoding: ResolvedEncoding,
}

/// The sources [`open_folder`](crate::open_folder) opened, and everything it
/// left out, so nothing is left out silently.
#[derive(Debug, Default)]
pub struct FolderSources {
    /// The opened files, ordered by path.
    pub sources: Vec<OpenedSource>,
    /// Entries and files that were not opened, each with the reason.
    pub skipped: Vec<SkippedSource>,
    /// Matching files beyond the file limit, which were not opened.
    pub files_over_limit: u64,
}

/// How [`open_folder`](crate::open_folder) ended.
#[derive(Debug)]
pub enum FolderOutcome {
    /// Every selected file was opened or reported.
    Completed(FolderSources),
    /// The token was cancelled; every file opened so far was closed again.
    Cancelled,
}

/// One entry of the folder that is not among the sources.
#[derive(Debug)]
pub struct SkippedSource {
    /// The entry.
    pub path: PathBuf,
    /// Why it was skipped.
    pub cause: SkipCause,
}

/// Why an entry is not among the sources.
#[derive(Debug)]
pub enum SkipCause {
    /// The folder walk did not enter or return it.
    Walk(SkipReason),
    /// The file matched but could not be opened or read.
    Open(ReadError),
}

/// What the user needs to know, for a list of skipped entries.
impl fmt::Display for SkippedSource {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let path = self.path.display();
        match &self.cause {
            // The read error names the path and says what to do.
            SkipCause::Open(error) => error.fmt(formatter),
            SkipCause::Walk(SkipReason::ReparsePoint) => write!(
                formatter,
                "{path} is a symbolic link or junction, which is not followed: open its target \
                 directly"
            ),
            SkipCause::Walk(SkipReason::AccessDenied) => write!(
                formatter,
                "{path} could not be listed: you do not have permission; ask its owner for read \
                 access"
            ),
            SkipCause::Walk(SkipReason::Unreadable(kind)) => {
                write!(formatter, "{path} could not be read: {kind}")
            }
            SkipCause::Walk(other) => write!(formatter, "{path} was skipped: {other:?}"),
        }
    }
}
