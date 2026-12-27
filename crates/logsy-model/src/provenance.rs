use crate::{ByteSpan, FileGeneration, SourceId};

/// Where a displayed line, event, match, field or chart value came from: the
/// source, the file generation and the byte span within that generation.
///
/// Two provenances are equal only if all three parts are equal. The same span
/// in a different generation is different evidence, because rotation or
/// truncation may have replaced the bytes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Provenance {
    source: SourceId,
    generation: FileGeneration,
    span: ByteSpan,
}

impl Provenance {
    /// Records that `span` was read from `generation` of `source`.
    pub const fn new(source: SourceId, generation: FileGeneration, span: ByteSpan) -> Self {
        Self {
            source,
            generation,
            span,
        }
    }

    /// The source the bytes were read from.
    pub const fn source(self) -> SourceId {
        self.source
    }

    /// The file generation the bytes were read from.
    pub const fn generation(self) -> FileGeneration {
        self.generation
    }

    /// The bytes, in the original encoding of that generation.
    pub const fn span(self) -> ByteSpan {
        self.span
    }
}
