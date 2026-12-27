use std::fmt;

use logsy_io::{PositionedReader, ReadError, SourceEvidence};
use logsy_model::{FileGeneration, SourceId};

use crate::TimedSource;

/// Several sources fixed at the length they had at one moment, so that
/// reading them twice gives the same records although the logs go on growing.
///
/// Make it before a chart, make the chart from [`inputs`](Self::inputs), and
/// keep it with the chart: the records behind any of its numbers are then
/// found by reading the same bytes again. It holds a file handle and a digest
/// per source, no log text.
#[derive(Debug, Default)]
pub struct FrozenSources {
    sources: Vec<Frozen>,
    failures: Vec<(SourceId, ReadError)>,
}

#[derive(Debug)]
struct Frozen {
    source: SourceId,
    generation: FileGeneration,
    reader: PositionedReader,
    evidence: SourceEvidence,
}

/// How a source differs from when it was frozen.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SourceChange {
    /// It is not among the open sources any more.
    Closed,
    /// It is at another file generation: rotated, truncated or replaced.
    Generation,
    /// Its file became shorter, or its last bytes of then are others now.
    Content,
    /// Its file cannot be read any more.
    Unreadable,
}

impl fmt::Display for SourceChange {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Closed => "it was closed",
            Self::Generation => "its file was rotated, truncated or replaced",
            Self::Content => "its content is different",
            Self::Unreadable => "it cannot be read",
        })
    }
}

impl FrozenSources {
    /// Freezes every source of `inputs` as it is now. One that cannot be read
    /// is left out and listed in [`failures`](Self::failures). It reads the
    /// last bytes of each source, so it belongs on a worker thread.
    pub fn freeze(inputs: &[TimedSource<'_>]) -> Self {
        let mut frozen = Self::default();
        for input in inputs {
            let source = input.source.source;
            let reader = input.source.reader.frozen();
            let taken = reader.and_then(|reader| Ok((SourceEvidence::of(&reader)?, reader)));
            match taken {
                Ok((evidence, reader)) => frozen.sources.push(Frozen {
                    source,
                    generation: input.source.generation,
                    reader,
                    evidence,
                }),
                Err(error) => frozen.failures.push((source, error)),
            }
        }
        frozen
    }

    /// The sources that could not be frozen, and why.
    pub fn failures(&self) -> &[(SourceId, ReadError)] {
        &self.failures
    }

    /// The frozen sources for which `keep` holds, as they were frozen: those
    /// a chart was made from when it left some out. Their file handles are
    /// duplicated; nothing is read.
    ///
    /// # Errors
    ///
    /// Returns [`ReadError::Metadata`] if a file handle cannot be duplicated.
    pub fn only(&self, keep: impl Fn(SourceId) -> bool) -> Result<Self, ReadError> {
        let mut kept = Self::default();
        for frozen in self.sources.iter().filter(|frozen| keep(frozen.source)) {
            kept.sources.push(Frozen {
                source: frozen.source,
                generation: frozen.generation,
                reader: frozen.reader.try_clone()?,
                evidence: frozen.evidence,
            });
        }
        Ok(kept)
    }

    /// `inputs` with each source read as it was when it was frozen. A source
    /// that was not frozen, or is at another generation now, is left out.
    pub fn inputs<'a>(&'a self, inputs: &[TimedSource<'a>]) -> Vec<TimedSource<'a>> {
        inputs
            .iter()
            .filter_map(|input| {
                let frozen = self.sources.iter().find(|frozen| {
                    frozen.source == input.source.source
                        && frozen.generation == input.source.generation
                })?;
                let mut input = *input;
                input.source.reader = &frozen.reader;
                Some(input)
            })
            .collect()
    }

    /// The frozen sources that are not what they were, given the sources that
    /// are open now. A source that only grew is not among them. It reads the
    /// last bytes of each source, so it belongs on a worker thread.
    pub fn changes(&self, inputs: &[TimedSource<'_>]) -> Vec<(SourceId, SourceChange)> {
        self.sources
            .iter()
            .filter_map(|frozen| Some((frozen.source, frozen.change(inputs)?)))
            .collect()
    }
}

impl Frozen {
    fn change(&self, inputs: &[TimedSource<'_>]) -> Option<SourceChange> {
        let Some(input) = inputs
            .iter()
            .find(|input| input.source.source == self.source)
        else {
            return Some(SourceChange::Closed);
        };
        if input.source.generation != self.generation {
            return Some(SourceChange::Generation);
        }
        match self.evidence.check(&self.reader) {
            Ok(check) => check.changed.map(|_| SourceChange::Content),
            Err(_) => Some(SourceChange::Unreadable),
        }
    }
}
