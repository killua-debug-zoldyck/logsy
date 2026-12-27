use crate::{ByteSpan, LineRange, Provenance};

/// One logical event (a log record) located in its source: the provenance
/// of its full byte span and the physical lines it covers.
///
/// The span runs from the first byte of its first line to the last byte of
/// its last line's content: the terminators between its lines are inside it
/// and the terminator after its last line is not, as for a line span. A
/// stack trace grouped with the line before it therefore keeps every byte
/// of the trace. Parsed attributes (timestamp, severity, fields) are not
/// part of the reference; they are derived from these bytes, which are read
/// lazily.
///
/// Events order by source, generation and position.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct EventRef {
    provenance: Provenance,
    lines: LineRange,
}

impl EventRef {
    /// The event whose bytes `provenance` identifies, covering `lines`.
    pub const fn new(provenance: Provenance, lines: LineRange) -> Self {
        Self { provenance, lines }
    }

    /// The source, generation and full byte span.
    pub const fn provenance(self) -> Provenance {
        self.provenance
    }

    /// The full byte span, in the original bytes of its generation.
    pub const fn span(self) -> ByteSpan {
        self.provenance.span()
    }

    /// The physical lines the event covers.
    pub const fn lines(self) -> LineRange {
        self.lines
    }
}
