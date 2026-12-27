use std::fs::{File, OpenOptions};
use std::io;
use std::os::windows::fs::{FileExt, OpenOptionsExt};
use std::path::Path;

use crate::FileSnapshot;
use crate::file_id::{FileId, exact_file_id};

/// `FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE` (values from
/// `winnt.h`), written out rather than adding a Windows bindings crate for
/// three constants.
const SHARE_READ_WRITE_DELETE: u32 = 0x1 | 0x2 | 0x4;

/// A source file opened for reading only, read at explicit 64-bit offsets.
///
/// Reads never use or move a shared cursor that callers depend on, so one
/// `SourceFile` can serve concurrent readers on several threads through `&self`.
///
/// The handle never requests write access: Logsy does not modify sources, and
/// a file marked read-only still opens. It shares read, write and delete
/// access, so while Logsy holds it the writer can still append, truncate,
/// rename (rotate) and delete the file; after a rename or delete the handle
/// keeps reading the bytes of the file it opened, not whatever now has its
/// path. Long paths (beyond `MAX_PATH`) are
/// supported because the standard library converts long absolute paths to
/// their `\\?\` form.
#[derive(Debug)]
pub struct SourceFile {
    file: File,
}

impl SourceFile {
    /// Opens `path` for reading, sharing read, write and delete access.
    ///
    /// The share mode is explicit rather than the standard library's default,
    /// so a change in `std` cannot start blocking writers.
    ///
    /// # Errors
    ///
    /// Returns the operating system error if the file does not exist, is a
    /// directory, cannot be opened with the current user's permissions, or is
    /// held by another process that does not share read access.
    pub fn open(path: &Path) -> io::Result<Self> {
        let file = OpenOptions::new()
            .read(true)
            .share_mode(SHARE_READ_WRITE_DELETE)
            .open(path)?;
        Ok(Self { file })
    }

    /// Another handle to the same open file, whatever has its path now.
    ///
    /// # Errors
    ///
    /// Returns the operating system error if the handle cannot be duplicated.
    pub fn try_clone(&self) -> io::Result<Self> {
        Ok(Self {
            file: self.file.try_clone()?,
        })
    }

    /// Reads up to `buf.len()` bytes starting at `offset`, returning how many
    /// were read.
    ///
    /// Returns `Ok(0)` when `offset` is at or past the end of the file,
    /// including offsets no Windows file can reach. A
    /// short count does not by itself mean the end was reached; callers that
    /// need a full buffer read again from the next offset.
    ///
    /// # Errors
    ///
    /// Returns the operating system error if the read fails, for example on a
    /// disconnected network share.
    pub fn read_at(&self, buf: &mut [u8], offset: u64) -> io::Result<usize> {
        // `seek_read` passes the offset in the request itself (Windows
        // `OVERLAPPED`), so concurrent reads on one handle do not interfere.
        // It does move the handle's cursor as a side effect, which is why this
        // type never offers cursor-based reads.
        match self.file.seek_read(buf, offset) {
            // `ReadFile` rejects offsets near the top of the signed 64-bit
            // range (Windows file positions are `LARGE_INTEGER`) with
            // ERROR_INVALID_PARAMETER instead of reporting the end of the
            // file. Such an offset is past the end of any real file, which is
            // confirmed against the length before the error is discarded.
            Err(error)
                if error.kind() == io::ErrorKind::InvalidInput
                    && offset >= self.current_len()? =>
            {
                Ok(0)
            }
            result => result,
        }
    }

    /// The file's length now. A growing source reports a larger value on a
    /// later call, so callers never cache it as final.
    ///
    /// # Errors
    ///
    /// Returns the operating system error if the metadata cannot be read.
    pub fn current_len(&self) -> io::Result<u64> {
        Ok(self.file.metadata()?.len())
    }

    /// The open file's ID (`FILE_ID_INFO`), or `None` where IDs are not
    /// reliable: on an SMB share or a file system without stable IDs.
    ///
    /// # Errors
    ///
    /// Returns the operating system error if the query fails for another
    /// reason, for example a disconnected share.
    pub fn file_id(&self) -> io::Result<Option<FileId>> {
        exact_file_id(&self.file)
    }

    /// The open file's length and times now. After a rename or delete these
    /// describe the file that was opened, not what now has its path.
    ///
    /// # Errors
    ///
    /// Returns the operating system error if the metadata cannot be read.
    pub fn snapshot(&self) -> io::Result<FileSnapshot> {
        Ok(FileSnapshot::from_metadata(&self.file.metadata()?))
    }
}
