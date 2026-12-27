use logsy_model::{ByteSpan, FileGeneration};

use crate::ResolvedEncoding;

/// Why a followed source started a new file generation.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ResetReason {
    /// The same file became shorter than what was read, or its content
    /// before the read position changed (emptied and rewritten, as
    /// copy-truncate rotation does).
    Truncated,
    /// The path now names a different file (rotation by rename, replacement,
    /// or a file recreated after it went missing).
    Replaced,
    /// The open file could no longer be read at all (its handle failed, as
    /// when a network share disconnects) and the path was opened again.
    /// Logsy cannot tell whether it is the same file, so it starts over
    /// rather than risk misplacing bytes.
    Reopened,
}

/// What [`FollowedSource::poll`](crate::FollowedSource::poll) found.
#[derive(Debug, PartialEq, Eq)]
pub enum FollowEvent<'a> {
    /// New bytes of `generation`, delivered exactly once, ending on a
    /// character boundary.
    Appended {
        /// The generation the bytes belong to.
        generation: FileGeneration,
        /// Where they are in that generation.
        span: ByteSpan,
        /// The bytes.
        bytes: &'a [u8],
        /// Bytes read but held back because they end inside a character.
        held_back: u64,
    },
    /// Nothing new.
    Idle {
        /// Bytes waiting for the rest of their character.
        held_back: u64,
    },
    /// The path names no file. The open file was read to its end and stays
    /// the current generation until a file appears at the path.
    Missing,
    /// A new generation starts at `encoding`'s content start. Everything
    /// derived from earlier generations (line indexes, offsets, line
    /// numbers) no longer describes the source and must be reset.
    Reset {
        /// The new generation.
        generation: FileGeneration,
        /// Why.
        reason: ResetReason,
        /// The new generation's encoding, detected again.
        encoding: ResolvedEncoding,
    },
}
