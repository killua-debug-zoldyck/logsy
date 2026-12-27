//! How a source changed since a task read it: what a timeline or a chart
//! made from it says about its own entries or numbers.

use std::collections::BTreeMap;

use logsy_model::{FileGeneration, SourceId};

use crate::{ReadingChoice, ReadingChoiceError, Session, SourceNow};

/// How a source changed since it was read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Freshness {
    /// It did not, as far as is known.
    Unchanged,
    /// Lines were added, which were not read.
    Grown,
    /// It was rotated, truncated or replaced: what was read is of the old
    /// file.
    Replaced,
    /// It was closed.
    Closed,
}

/// One source as it was when it was read.
#[derive(Clone, Debug)]
pub(crate) struct SourceRead {
    pub(crate) source: SourceId,
    pub(crate) label: String,
    pub(crate) generation: FileGeneration,
    pub(crate) len: u64,
    /// How it was read, so that its records can be found again the same
    /// way.
    pub(crate) reading: ReadingChoice,
    /// What the choice lacked for its events to be placed on the timeline:
    /// a choice from before that was checked can still lack a zone.
    pub(crate) lacks: Option<ReadingChoiceError>,
}

impl SourceRead {
    /// Those of `read` whose choice lacks what their times need to be placed
    /// on the timeline, each with its id, its name and what it lacks.
    pub(crate) fn lacking(
        read: &[Self],
    ) -> impl Iterator<Item = (SourceId, &str, ReadingChoiceError)> {
        read.iter()
            .filter_map(|one| Some((one.source, one.label.as_str(), one.lacks?)))
    }

    /// How the source changed since, given the session and what the live
    /// driver knows of each open source; and whether it is open.
    pub(crate) fn freshness(
        &self,
        session: &Session,
        sources: &BTreeMap<SourceId, SourceNow>,
    ) -> (Freshness, bool) {
        let Some(source) = session.source(self.source) else {
            return (Freshness::Closed, false);
        };
        let generation = source.file().map(|file| file.generation);
        let now = sources.get(&self.source);
        let freshness = if generation.is_some_and(|generation| generation != self.generation) {
            Freshness::Replaced
        } else if now.is_some_and(|now| now.source_len > self.len) {
            Freshness::Grown
        } else {
            Freshness::Unchanged
        };
        (freshness, generation.is_some())
    }
}
