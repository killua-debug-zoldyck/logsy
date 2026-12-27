use logsy_model::{ByteOffset, ByteSpan};
use logsy_platform::{FileIdentity, IdentityQuality, PathIdentity};

use crate::{ByteDigest, PositionedReader, ReadError, ResetReason, TRUNCATION_ANCHOR_LEN};

/// What is remembered of a source that is closed, to tell when it is opened
/// again whether it is still the same file with the same content so far. It
/// holds no log text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SourceEvidence {
    /// The file.
    pub identity: FileIdentity,
    /// A digest of its last bytes, up to [`TRUNCATION_ANCHOR_LEN`]: the
    /// same rule by which a followed source notices that it was emptied and
    /// written again.
    pub tail: ByteDigest,
}

/// The outcome of [`SourceEvidence::check`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EvidenceCheck {
    /// Why the source is not the same any more, or `None` if it is, apart
    /// from bytes appended since.
    pub changed: Option<ResetReason>,
    /// How reliably the file was recognised.
    pub quality: IdentityQuality,
}

impl SourceEvidence {
    /// The evidence of `reader`'s source as it is now. Reads its last bytes,
    /// so it belongs on a worker thread.
    ///
    /// # Errors
    ///
    /// Returns the [`ReadError`] if its metadata or last bytes cannot be
    /// read.
    pub fn of(reader: &PositionedReader) -> Result<Self, ReadError> {
        let identity = identity_of(reader)?;
        let len = reader.current_len()?;
        let start = len.saturating_sub(TRUNCATION_ANCHOR_LEN as u64);
        let tail = ByteSpan::new(ByteOffset::new(start), ByteOffset::new(len))?;
        let missing = || ReadError::Metadata {
            path: reader.path().to_owned(),
            source: std::io::Error::other("the file became shorter while it was read"),
        };
        Ok(Self {
            identity,
            tail: ByteDigest::of(reader, tail)?.ok_or_else(missing)?,
        })
    }

    /// Whether `reader`, opened after this evidence was taken, reads the same
    /// source, which may have grown.
    ///
    /// Another file is [`ResetReason::Replaced`]. The same file is
    /// [`ResetReason::Truncated`] if it is shorter now or its old last bytes
    /// changed. A file that was emptied and written again with the same bytes
    /// at that place is not noticed.
    ///
    /// # Errors
    ///
    /// Returns the [`ReadError`] if its metadata or those bytes cannot be
    /// read.
    pub fn check(&self, reader: &PositionedReader) -> Result<EvidenceCheck, ReadError> {
        let file = self.identity.check(&identity_of(reader)?);
        let changed = if file.identity != PathIdentity::Same {
            Some(ResetReason::Replaced)
        } else if ByteDigest::of(reader, self.tail.span)? != Some(self.tail) {
            Some(ResetReason::Truncated)
        } else {
            None
        };
        Ok(EvidenceCheck {
            changed,
            quality: file.quality,
        })
    }
}

fn identity_of(reader: &PositionedReader) -> Result<FileIdentity, ReadError> {
    FileIdentity::of(reader.file()).map_err(|source| ReadError::Metadata {
        path: reader.path().to_owned(),
        source,
    })
}
