use std::fs::Metadata;
use std::io;
use std::path::Path;
use std::time::SystemTime;

/// What the file system reports about a file at one moment: its length and
/// its last-write and creation times (when the file system keeps them).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FileSnapshot {
    /// The length, in bytes.
    pub len: u64,
    /// The last-write time.
    pub modified: Option<SystemTime>,
    /// The creation time.
    pub created: Option<SystemTime>,
}

impl FileSnapshot {
    /// The file that `path` names now, or `None` if it names nothing.
    ///
    /// # Errors
    ///
    /// Returns the operating system error for anything but a missing file,
    /// such as access denied or a disconnected share.
    pub fn of_path(path: &Path) -> io::Result<Option<Self>> {
        match std::fs::metadata(path) {
            Ok(metadata) => Ok(Some(Self::from_metadata(&metadata))),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(error),
        }
    }

    pub(crate) fn from_metadata(metadata: &Metadata) -> Self {
        Self {
            len: metadata.len(),
            modified: metadata.modified().ok(),
            created: metadata.created().ok(),
        }
    }
}
