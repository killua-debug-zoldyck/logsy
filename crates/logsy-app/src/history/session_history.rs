use std::path::{Path, PathBuf};

use logsy_io::{EncodingChoice, SourceEvidence};
use logsy_model::{FileGeneration, SourceId};

use crate::{HistoryError, HistoryLimit};

/// One source of this session, open or closed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HistoryEntry {
    /// The source. It keeps its identifier when it is reopened.
    pub source: SourceId,
    /// The path it was opened from.
    pub path: PathBuf,
    /// How its encoding was chosen, to open it the same way again.
    pub choice: EncodingChoice,
    /// Its file generation when it was opened or, once closed, its last one.
    pub generation: FileGeneration,
    /// Whether it is open.
    pub state: SourceState,
}

/// Whether a source of the history is open.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SourceState {
    /// It is open.
    Open,
    /// It was closed.
    Closed {
        /// What was remembered of its file, to recognise it when it is
        /// reopened. `None` until it was taken, or if it could not be: the
        /// file then counts as changed.
        evidence: Option<SourceEvidence>,
    },
}

/// Every source opened in this session, the most recently opened first,
/// closed ones included. It lives in memory only.
///
/// Beyond its limit the closed source that was opened longest ago is
/// forgotten, and counted in [`forgotten`](Self::forgotten); open sources
/// always stay.
#[derive(Clone, Debug, Default)]
pub struct SessionHistory {
    limit: HistoryLimit,
    entries: Vec<HistoryEntry>,
    forgotten: u64,
}

impl SessionHistory {
    /// An empty history of at most `limit` sources.
    pub fn new(limit: HistoryLimit) -> Self {
        Self {
            limit,
            ..Self::default()
        }
    }

    /// Adds `source`, just opened from `path`, at the front.
    ///
    /// # Errors
    ///
    /// Returns [`HistoryError::AlreadyListed`] if it is in the history; a
    /// closed source is [`reopened`](Self::reopened) instead.
    pub fn opened(
        &mut self,
        source: SourceId,
        path: &Path,
        choice: EncodingChoice,
        generation: FileGeneration,
    ) -> Result<(), HistoryError> {
        if self.entry(source).is_some() {
            return Err(HistoryError::AlreadyListed { source });
        }
        let entry = HistoryEntry {
            source,
            path: path.to_owned(),
            choice,
            generation,
            state: SourceState::Open,
        };
        self.entries.insert(0, entry);
        self.forget_oldest();
        Ok(())
    }

    /// Records that `source` was closed while its file was at `generation`.
    /// Nothing is read here; hand over its evidence with
    /// [`evidence_taken`](Self::evidence_taken) when a worker has it.
    ///
    /// # Errors
    ///
    /// Returns [`HistoryError::UnknownSource`] if it is not in the history.
    pub fn closed(
        &mut self,
        source: SourceId,
        generation: FileGeneration,
    ) -> Result<(), HistoryError> {
        let index = self.index_of(source)?;
        self.entries[index].generation = generation;
        self.entries[index].state = SourceState::Closed { evidence: None };
        self.forget_oldest();
        Ok(())
    }

    /// Keeps the evidence that was taken when `source` was closed. Ignored if
    /// the source is open again, because it is out of date then.
    ///
    /// # Errors
    ///
    /// Returns [`HistoryError::UnknownSource`] if it is not in the history.
    pub fn evidence_taken(
        &mut self,
        source: SourceId,
        taken: SourceEvidence,
    ) -> Result<(), HistoryError> {
        let index = self.index_of(source)?;
        if let SourceState::Closed { evidence } = &mut self.entries[index].state {
            *evidence = Some(taken);
        }
        Ok(())
    }

    /// Records that `source` is open again, at `generation`, and moves it to
    /// the front.
    ///
    /// # Errors
    ///
    /// Returns [`HistoryError::UnknownSource`] if it is not in the history
    /// and [`HistoryError::StillOpen`] if it was not closed.
    pub fn reopened(
        &mut self,
        source: SourceId,
        generation: FileGeneration,
    ) -> Result<(), HistoryError> {
        let index = self.index_of(source)?;
        if self.entries[index].state == SourceState::Open {
            return Err(HistoryError::StillOpen { source });
        }
        let mut entry = self.entries.remove(index);
        entry.generation = generation;
        entry.state = SourceState::Open;
        self.entries.insert(0, entry);
        Ok(())
    }

    /// The entry of `source`.
    pub fn entry(&self, source: SourceId) -> Option<&HistoryEntry> {
        self.entries.iter().find(|entry| entry.source == source)
    }

    /// Every entry, the most recently opened first.
    pub fn iter(&self) -> impl Iterator<Item = &HistoryEntry> {
        self.entries.iter()
    }

    /// How many closed sources were forgotten because of the limit.
    pub fn forgotten(&self) -> u64 {
        self.forgotten
    }

    fn index_of(&self, source: SourceId) -> Result<usize, HistoryError> {
        self.entries
            .iter()
            .position(|entry| entry.source == source)
            .ok_or(HistoryError::UnknownSource { source })
    }

    fn forget_oldest(&mut self) {
        while self.entries.len() > self.limit.get() {
            let oldest = self
                .entries
                .iter()
                .rposition(|entry| entry.state != SourceState::Open);
            let Some(oldest) = oldest else {
                return;
            };
            self.entries.remove(oldest);
            self.forgotten += 1;
        }
    }
}
