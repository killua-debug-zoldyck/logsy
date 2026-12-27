use std::path::{Path, PathBuf};

use logsy_model::{ByteOffset, ByteSpan, FileGeneration};
use logsy_platform::{IdentityQuality, OpenFailure, PathIdentity};

use crate::{
    AppendReader, Appended, EncodingChoice, FollowEvent, PositionedReader, ReadError, ReadLimits,
    ResetReason, ResolvedEncoding, SourceStatus, detect_source_encoding,
};

/// Bytes kept from just before the read position to notice a file that was
/// emptied and rewritten past that position between two polls (copy-truncate
/// rotation): if they change, the content was replaced. 64 bytes make an
/// accidental match of rewritten log text very unlikely and cost one small
/// read per poll. This is part of the detection rule, not a tuning knob.
/// With a read limit below it, the anchor is the read limit long, so it is
/// always read in one piece.
pub const TRUNCATION_ANCHOR_LEN: usize = 64;

/// Follows the source at a path across truncation, rotation and
/// replacement, assigning a new [`FileGeneration`] each time the
/// bytes it describes stop being the same file's.
///
/// # Reopen/reset policy
///
/// Each [`poll`](Self::poll):
///
/// 1. checks whether the path still names the open file, by size and
///    timestamp heuristics (`logsy_platform::check_path_identity`; a
///    degraded identity until file IDs arrive);
/// 2. if it does not, **drains** the open file first: bytes the writer
///    appended before rotating are delivered in the old generation. Once
///    the old file has nothing more, the path is **reopened** as a new
///    generation ([`ResetReason::Replaced`]); if the path names nothing,
///    [`FollowEvent::Missing`] is reported and the old file is kept;
/// 3. if it does, checks for **truncation**: the file is shorter than what
///    was delivered, or the last bytes before the read position changed
///    (emptied and rewritten). Either starts a new generation of the same
///    file from its start ([`ResetReason::Truncated`]);
/// 4. otherwise delivers what was appended, as `AppendReader` does.
///
/// A new generation always re-detects the encoding and starts at its
/// content start, and its number is greater than every earlier one, so
/// anything that still refers to an older generation can be rejected.
///
/// A poll that fails (an unreachable network share, access denied) leaves
/// all of this unchanged and is counted in [`status`](Self::status); the
/// next poll tries again, so nothing is skipped or delivered twice.
#[derive(Debug)]
pub struct FollowedSource {
    path: PathBuf,
    choice: EncodingChoice,
    limits: ReadLimits,
    reader: PositionedReader,
    encoding: ResolvedEncoding,
    append: AppendReader,
    generation: FileGeneration,
    /// The last delivered bytes, at most `TRUNCATION_ANCHOR_LEN` (and at
    /// most the read limit), ending at the read position.
    anchor: Vec<u8>,
    scratch: Vec<u8>,
    /// How the last identity check was decided.
    quality: Option<IdentityQuality>,
    /// Polls that failed in a row since the last successful one.
    failures: u32,
}

impl FollowedSource {
    /// Opens `path` as generation [`FileGeneration::FIRST`], following it
    /// from its content start.
    ///
    /// # Errors
    ///
    /// Returns the [`ReadError`] if the file cannot be opened or its first
    /// bytes read.
    pub fn open(
        path: &Path,
        choice: EncodingChoice,
        limits: ReadLimits,
    ) -> Result<Self, ReadError> {
        Self::resume(
            PositionedReader::open(path, limits)?,
            choice,
            FileGeneration::FIRST,
        )
    }

    /// Follows the file that `reader` has open, from its content start, as
    /// `generation`: a source that was closed and opened again keeps or
    /// advances its generation.
    ///
    /// # Errors
    ///
    /// Returns the [`ReadError`] if the file's first bytes cannot be read.
    pub fn resume(
        reader: PositionedReader,
        choice: EncodingChoice,
        generation: FileGeneration,
    ) -> Result<Self, ReadError> {
        let encoding = detect_source_encoding(&reader, choice)?;
        let limits = reader.limits();
        Ok(Self {
            path: reader.path().to_owned(),
            choice,
            limits,
            append: AppendReader::new(encoding, encoding.content_start, limits),
            reader,
            encoding,
            generation,
            anchor: Vec::new(),
            scratch: Vec::new(),
            quality: None,
            failures: 0,
        })
    }

    /// The current generation.
    pub fn generation(&self) -> FileGeneration {
        self.generation
    }

    /// The current generation's encoding.
    pub fn encoding(&self) -> ResolvedEncoding {
        self.encoding
    }

    /// How reliably the last poll decided that the path still names the
    /// open file, or `None` before the first poll. `Degraded` (size and
    /// timestamp heuristics) is shown to the user; it is always degraded
    /// until file IDs arrive.
    pub fn identity_quality(&self) -> Option<IdentityQuality> {
        self.quality
    }

    /// Whether the last poll succeeded, or how many polls in a row failed
    ///. A follower never gives up on its own: it is
    /// [`SourceStatus::Connected`] or [`SourceStatus::Retrying`];
    /// [`SourceMonitor`](crate::SourceMonitor) decides when to stop.
    pub fn status(&self) -> SourceStatus {
        match self.failures {
            0 => SourceStatus::Connected,
            failures => SourceStatus::Retrying { failures },
        }
    }

    /// The reader of the current generation's file.
    pub fn reader(&self) -> &PositionedReader {
        &self.reader
    }

    /// Applies the reopen/reset policy once and reports what happened.
    ///
    /// A failed poll changes nothing: the follower keeps its file, position
    /// and generation, counts the failure in [`status`](Self::status), and
    /// the next poll tries again. After a failure, if the open file itself
    /// can no longer be read (its handle failed, as when a network share
    /// disconnects), the next poll opens the path again as a new generation
    /// ([`ResetReason::Reopened`]).
    ///
    /// # Errors
    ///
    /// Returns the [`ReadError`] if metadata or bytes cannot be read, the
    /// path cannot be reopened for a reason other than being missing (or,
    /// after a failed handle, for any reason), or the generation number
    /// would overflow.
    pub fn poll(&mut self) -> Result<FollowEvent<'_>, ReadError> {
        // The returned event borrows `self`, so a failure is counted before
        // anything can fail, and every successful return resets the count.
        let handle_failed = self.failures > 0 && self.reader.current_len().is_err();
        self.failures = self.failures.saturating_add(1);
        if handle_failed {
            return self.reopen_failed_handle();
        }
        let check = self.reader.path_identity()?;
        self.quality = Some(check.quality);
        let identity = check.identity;
        if identity != PathIdentity::Same {
            if self.has_pending_bytes()? {
                return self.deliver();
            }
            return match identity {
                PathIdentity::Missing => self.succeed(FollowEvent::Missing),
                _ => self.reopen(),
            };
        }
        if self.anchor_changed()? {
            return self.restart(ResetReason::Truncated);
        }
        self.deliver()
    }

    /// Whether the open file has bytes not yet delivered.
    fn has_pending_bytes(&self) -> Result<bool, ReadError> {
        Ok(self.reader.current_len()? > self.append.position().get())
    }

    fn deliver(&mut self) -> Result<FollowEvent<'_>, ReadError> {
        if self.reader.current_len()? < self.append.position().get() {
            return self.restart(ResetReason::Truncated);
        }
        match self.append.poll(&self.reader)? {
            Appended::Bytes {
                span,
                bytes,
                held_back,
            } => {
                let keep = TRUNCATION_ANCHOR_LEN.min(self.limits.max_read_len());
                remember(&mut self.anchor, bytes, keep);
                self.failures = 0;
                Ok(FollowEvent::Appended {
                    generation: self.generation,
                    span,
                    bytes,
                    held_back,
                })
            }
            Appended::Nothing { held_back } => {
                self.failures = 0;
                Ok(FollowEvent::Idle { held_back })
            }
            // It shrank after the check above: the next poll restarts.
            Appended::Shrunk { .. } => {
                self.failures = 0;
                Ok(FollowEvent::Idle { held_back: 0 })
            }
        }
    }

    /// Whether the bytes just before the read position changed.
    fn anchor_changed(&mut self) -> Result<bool, ReadError> {
        if self.anchor.is_empty() {
            return Ok(false);
        }
        let end = self.append.position().get();
        // The anchor was delivered from this file, so it starts at or after
        // the content start and cannot underflow.
        let start = end - self.anchor.len() as u64;
        let span = ByteSpan::new(ByteOffset::new(start), ByteOffset::new(end))?;
        let read = self.reader.read_span(span, &mut self.scratch)?;
        Ok(read != span || self.scratch != self.anchor)
    }

    /// Opens the path again as a new generation.
    fn reopen(&mut self) -> Result<FollowEvent<'_>, ReadError> {
        match PositionedReader::open(&self.path, self.limits) {
            Ok(reader) => {
                self.reader = reader;
                self.restart(ResetReason::Replaced)
            }
            Err(ReadError::Open {
                reason: OpenFailure::NotFound,
                ..
            }) => self.succeed(FollowEvent::Missing),
            Err(error) => Err(error),
        }
    }

    /// Opens the path again after the open file's handle failed. Unlike a
    /// rotation, a missing path is a failure here: nothing can be read.
    fn reopen_failed_handle(&mut self) -> Result<FollowEvent<'_>, ReadError> {
        self.reader = PositionedReader::open(&self.path, self.limits)?;
        self.restart(ResetReason::Reopened)
    }

    /// Records a successful poll that reports `event`, which does not
    /// borrow the follower.
    fn succeed(&mut self, event: FollowEvent<'static>) -> Result<FollowEvent<'static>, ReadError> {
        self.failures = 0;
        Ok(event)
    }

    /// Starts the next generation of the current reader's file.
    fn restart(&mut self, reason: ResetReason) -> Result<FollowEvent<'_>, ReadError> {
        let generation = self.generation.checked_next()?;
        let encoding = detect_source_encoding(&self.reader, self.choice)?;
        self.generation = generation;
        self.encoding = encoding;
        self.append = AppendReader::new(encoding, encoding.content_start, self.limits);
        self.anchor.clear();
        self.failures = 0;
        Ok(FollowEvent::Reset {
            generation,
            reason,
            encoding,
        })
    }
}

/// Keeps the last `keep` bytes of what was delivered.
fn remember(anchor: &mut Vec<u8>, delivered: &[u8], keep: usize) {
    anchor.extend_from_slice(delivered);
    let excess = anchor.len().saturating_sub(keep);
    anchor.drain(..excess);
}
