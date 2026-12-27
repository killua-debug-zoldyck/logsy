use logsy_model::{ByteOffset, ByteSpan};

use crate::{PositionedReader, ReadError};

/// FNV-1a, 64 bits: the standard offset basis and prime.
const OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const PRIME: u64 = 0x0000_0100_0000_01b3;

/// A 64-bit digest of some bytes of a source, to notice later that they
/// changed without keeping them.
///
/// The function is FNV-1a. Digests may be stored, so it never changes
/// (`std`'s hashers may, between Rust releases). It finds accidental changes;
/// it is not a defence against somebody who wants two texts to look alike,
/// and the digest of a very short text can be guessed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ByteDigest {
    /// The bytes.
    pub span: ByteSpan,
    /// Their digest.
    pub value: u64,
}

impl ByteDigest {
    /// The digest of `span` as `reader` reads it now, or `None` if the
    /// source ends before the span does. All of the span is read, in pieces
    /// within the read limit: the caller bounds its length.
    ///
    /// # Errors
    ///
    /// Returns the [`ReadError`] if the bytes cannot be read.
    pub fn of(reader: &PositionedReader, span: ByteSpan) -> Result<Option<Self>, ReadError> {
        let max_piece = reader.limits().max_read_len() as u64;
        let end = span.end().get();
        let mut value = OFFSET_BASIS;
        let mut piece = Vec::new();
        let mut at = span.start().get();
        while at < end {
            // Cannot overflow: at most `end`.
            let piece_end = at + max_piece.min(end - at);
            let wanted = ByteSpan::new(ByteOffset::new(at), ByteOffset::new(piece_end))?;
            if reader.read_span(wanted, &mut piece)? != wanted {
                return Ok(None);
            }
            for byte in &piece {
                value = (value ^ u64::from(*byte)).wrapping_mul(PRIME);
            }
            at = piece_end;
        }
        Ok(Some(Self { span, value }))
    }
}
