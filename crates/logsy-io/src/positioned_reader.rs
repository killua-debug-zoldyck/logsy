use std::path::{Path, PathBuf};

use logsy_model::{ByteOffset, ByteSpan};
use logsy_platform::{IdentityCheck, OpenFailure, SourceFile, check_path_identity};

use crate::{ReadError, ReadLimits};

/// Reads byte ranges of one source at 64-bit offsets.
///
/// Reads take `&self` and do not depend on one another, so a single reader
/// can be shared by indexing, rendering and search threads. Each read is
/// bounded by the reader's [`ReadLimits`].
#[derive(Debug)]
pub struct PositionedReader {
    path: PathBuf,
    file: SourceFile,
    limits: ReadLimits,
    /// Where the source ends for this reader, if it is frozen.
    end: Option<u64>,
}

impl PositionedReader {
    /// Opens the source at `path` for reading only.
    ///
    /// # Errors
    ///
    /// Returns [`ReadError::Open`], with an [`OpenFailure`] reason, if the
    /// file is missing, is a folder, is held exclusively by another process or
    /// cannot be opened with the user's permissions.
    pub fn open(path: &Path, limits: ReadLimits) -> Result<Self, ReadError> {
        let file = SourceFile::open(path).map_err(|source| ReadError::Open {
            path: path.to_owned(),
            reason: OpenFailure::classify(path, &source),
            source,
        })?;
        Ok(Self {
            path: path.to_owned(),
            file,
            limits,
            end: None,
        })
    }

    /// A reader of the same open file that ends at the length the source has
    /// now: what is appended later does not exist for it. Work that reads a
    /// growing source more than once, such as a chart and then its records,
    /// gives the same answer each time through one frozen reader.
    ///
    /// It does not freeze the content: a file that is truncated becomes
    /// shorter for it too, and rewritten bytes are read as they are then.
    ///
    /// # Errors
    ///
    /// Returns [`ReadError::Metadata`] if the length cannot be read or the
    /// file handle cannot be duplicated.
    pub fn frozen(&self) -> Result<Self, ReadError> {
        let end = self.current_len()?;
        Ok(Self {
            end: Some(end),
            ..self.try_clone()?
        })
    }

    /// A frozen reader of the same open file that ends at `end`, or where the
    /// file does now if that is before: for work that may only look at the
    /// start of a source.
    ///
    /// # Errors
    ///
    /// As [`frozen`](Self::frozen).
    pub fn ending_at(&self, end: u64) -> Result<Self, ReadError> {
        let frozen = self.frozen()?;
        Ok(Self {
            end: frozen.end.map(|len| len.min(end)),
            ..frozen
        })
    }

    /// Another reader of the same open file, for another owner. It keeps the
    /// file open on its own, whatever happens to its path.
    ///
    /// # Errors
    ///
    /// Returns [`ReadError::Metadata`] if the file handle cannot be
    /// duplicated.
    pub fn try_clone(&self) -> Result<Self, ReadError> {
        let file = self
            .file
            .try_clone()
            .map_err(|source| ReadError::Metadata {
                path: self.path.clone(),
                source,
            })?;
        Ok(Self {
            path: self.path.clone(),
            file,
            limits: self.limits,
            end: self.end,
        })
    }

    /// Another reader of the very same file with a handle of its own, made by
    /// opening the path again, with this reader's limits and end. Windows
    /// serializes the reads made through one handle, so threads that read in
    /// parallel each need their own; a clone ([`try_clone`](Self::try_clone))
    /// shares the handle's file object and does not help.
    ///
    /// Returns `None` if the path no longer names this file, or if whether it
    /// does cannot be told exactly (a file system without reliable file IDs,
    /// such as some network shares): the caller then keeps reading through
    /// this reader.
    ///
    /// # Errors
    ///
    /// Returns [`ReadError::Metadata`] if this file's ID cannot be read.
    pub fn reopen(&self) -> Result<Option<Self>, ReadError> {
        let metadata = |source| ReadError::Metadata {
            path: self.path.clone(),
            source,
        };
        let Some(id) = self.file.file_id().map_err(metadata)? else {
            return Ok(None);
        };
        // A path that cannot be opened now is not this file's any more.
        let Ok(file) = SourceFile::open(&self.path) else {
            return Ok(None);
        };
        if file.file_id().map_err(metadata)? != Some(id) {
            return Ok(None);
        }
        Ok(Some(Self {
            path: self.path.clone(),
            file,
            limits: self.limits,
            end: self.end,
        }))
    }

    /// The limits every read through this reader obeys.
    pub fn limits(&self) -> ReadLimits {
        self.limits
    }

    /// The path the source was opened from.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// The open file, for evidence of what it is.
    pub(crate) fn file(&self) -> &SourceFile {
        &self.file
    }

    /// Whether the path this reader was opened from still names its file,
    /// and how reliably that was decided (degraded heuristics until file IDs).
    ///
    /// # Errors
    ///
    /// Returns [`ReadError::Metadata`] if either file's metadata cannot be
    /// read.
    pub fn path_identity(&self) -> Result<IdentityCheck, ReadError> {
        check_path_identity(&self.file, &self.path).map_err(|source| ReadError::Metadata {
            path: self.path.clone(),
            source,
        })
    }

    /// The source's length now; it grows as the source is appended to, unless
    /// this reader is [`frozen`](Self::frozen).
    ///
    /// # Errors
    ///
    /// Returns [`ReadError::Metadata`] if the length cannot be read.
    pub fn current_len(&self) -> Result<u64, ReadError> {
        let len = self
            .file
            .current_len()
            .map_err(|source| ReadError::Metadata {
                path: self.path.clone(),
                source,
            })?;
        Ok(self.end.map_or(len, |end| len.min(end)))
    }

    /// Fills `buf` with the bytes starting at `offset` and returns how many
    /// were read.
    ///
    /// The count is less than `buf.len()` only when the end of the source was
    /// reached; bytes of `buf` past the count are left unchanged. Reading at
    /// or past the end returns `Ok(0)`.
    ///
    /// # Errors
    ///
    /// Returns [`ReadError::ReadTooLarge`] if `buf` is longer than the
    /// configured limit, and [`ReadError::Read`] if the operating system
    /// reports a failure.
    pub fn read_at(&self, offset: ByteOffset, buf: &mut [u8]) -> Result<usize, ReadError> {
        self.limits.check(buf.len() as u64)?;
        let available = self
            .end
            .map_or(u64::MAX, |end| end.saturating_sub(offset.get()));
        let len = usize::try_from(available).map_or(buf.len(), |most| most.min(buf.len()));
        let buf = &mut buf[..len];
        let mut filled = 0;
        while filled < buf.len() {
            // No byte exists past u64::MAX, so an overflowing position is
            // simply the end of the source.
            let Some(position) = offset.get().checked_add(filled as u64) else {
                break;
            };
            let read = self
                .file
                .read_at(&mut buf[filled..], position)
                .map_err(|source| ReadError::Read {
                    path: self.path.clone(),
                    offset: ByteOffset::new(position),
                    source,
                })?;
            if read == 0 {
                break;
            }
            filled += read;
        }
        Ok(filled)
    }

    /// Replaces the contents of `out` with the bytes of `span` and returns
    /// the span actually read.
    ///
    /// The returned span is shorter than `span` when the source ends inside
    /// it, and empty when the source ends before it. `out` is reused, so
    /// repeated reads need not allocate.
    ///
    /// # Errors
    ///
    /// Returns [`ReadError::ReadTooLarge`] if `span` is longer than the
    /// configured limit (checked before `out` grows), and
    /// [`ReadError::Read`] if the operating system reports a failure.
    pub fn read_span(&self, span: ByteSpan, out: &mut Vec<u8>) -> Result<ByteSpan, ReadError> {
        let len = self.limits.check(span.len())?;
        out.clear();
        out.resize(len, 0);
        let read = self.read_at(span.start(), out)?;
        out.truncate(read);
        // Cannot overflow: `read` is at most `span.len()`.
        let end = ByteOffset::new(span.start().get() + read as u64);
        Ok(ByteSpan::new(span.start(), end)?)
    }
}
