use logsy_model::{ByteOffset, ByteSpan};

use crate::character_boundary::complete_prefix_len;
use crate::{PositionedReader, ReadError, ReadLimits, ResolvedEncoding};

/// What [`AppendReader::poll`] found.
#[derive(Debug, PartialEq, Eq)]
pub enum Appended<'a> {
    /// New bytes, delivered exactly once: they start where the previous
    /// delivery ended and end on a character boundary.
    Bytes {
        /// Where the bytes are in the source.
        span: ByteSpan,
        /// The bytes.
        bytes: &'a [u8],
        /// Bytes after `span` that were read but held back because they end
        /// inside a character; they are delivered once it is complete.
        held_back: u64,
    },
    /// Nothing new, apart from `held_back` bytes of an incomplete character.
    Nothing {
        /// Bytes waiting for the rest of their character.
        held_back: u64,
    },
    /// The source is shorter than what was already delivered: it was
    /// truncated or replaced (rotation is detected elsewhere). Nothing moved;
    /// the caller decides how to resume.
    Shrunk {
        /// What was delivered so far.
        position: ByteOffset,
        /// The source's current length.
        len: u64,
    },
}

/// Follows a growing source: each [`poll`](Self::poll) returns the bytes
/// appended since the previous one, exactly once and in order.
///
/// Deliveries never end inside a character: an incomplete UTF-8 sequence, an
/// odd UTF-16 byte or a UTF-16 high surrogate without its pair is held back
/// until the writer completes it, so decoding each delivery on its own never
/// shows a split as U+FFFD. Bytes that can never complete a character are
/// delivered, for the decoder to replace. Partial records (a final line
/// without its terminator) are delivered as they arrive; a `LineIndex` fed
/// with the deliveries counts such a line as partial and completes it when
/// its terminator arrives.
///
/// Each poll reads at most one read limit of bytes, so a large append arrives
/// over several polls; poll until [`Appended::Nothing`].
#[derive(Debug)]
pub struct AppendReader {
    encoding: ResolvedEncoding,
    position: u64,
    max_read: usize,
    buf: Vec<u8>,
}

impl AppendReader {
    /// Follows a source in `encoding` from `start`, the first byte not yet
    /// delivered (for a new source, its encoding's `content_start`), reading
    /// at most `limits.max_read_len()` bytes per poll.
    pub fn new(encoding: ResolvedEncoding, start: ByteOffset, limits: ReadLimits) -> Self {
        Self {
            encoding,
            position: start.get(),
            max_read: limits.max_read_len(),
            buf: Vec::new(),
        }
    }

    /// The first byte not yet delivered.
    pub fn position(&self) -> ByteOffset {
        ByteOffset::new(self.position)
    }

    /// Reads what was appended since the last delivery.
    ///
    /// # Errors
    ///
    /// Returns the [`ReadError`] if the source's length or bytes cannot be
    /// read, including [`ReadError::ReadTooLarge`] if this reader's limit
    /// exceeds `reader`'s.
    pub fn poll(&mut self, reader: &PositionedReader) -> Result<Appended<'_>, ReadError> {
        let len = reader.current_len()?;
        if len < self.position {
            return Ok(Appended::Shrunk {
                position: ByteOffset::new(self.position),
                len,
            });
        }
        let want = usize::try_from(len - self.position)
            .map_or(self.max_read, |available| available.min(self.max_read));
        if want == 0 {
            return Ok(Appended::Nothing { held_back: 0 });
        }
        self.buf.resize(want, 0);
        let start = ByteOffset::new(self.position);
        let read = reader.read_at(start, &mut self.buf)?;
        let complete = complete_prefix_len(self.encoding.encoding, &self.buf[..read]);
        // Bytes beyond those read are not counted: they are simply not read
        // yet.
        let held_back = (read - complete) as u64;
        if complete == 0 {
            return Ok(Appended::Nothing { held_back });
        }
        // Cannot overflow: `complete` bytes were read at `position`.
        self.position += complete as u64;
        Ok(Appended::Bytes {
            span: ByteSpan::new(start, ByteOffset::new(self.position))?,
            bytes: &self.buf[..complete],
            held_back,
        })
    }
}
