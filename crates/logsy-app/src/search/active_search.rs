use std::ops::Range;
use std::sync::Arc;

use logsy_io::{PositionedReader, ResolvedEncoding};
use logsy_model::{ByteOffset, FileGeneration, SourceId};
use logsy_search::{CapNotice, SearchMatch, SearchSummary, SourceMatch};

use super::match_steps::{Known, StepFrom, step};
use super::{Findings, ResultText, Step, StepNotice};
use crate::list_texts::ListTexts;
use crate::row_marks::RowMarks;
use crate::{RequestEpoch, Row, RowSlot, SearchInput};

/// A search of one file generation, running or ended, with everything that
/// is shown of it.
#[derive(Debug)]
pub struct ActiveSearch {
    pub(crate) source: SourceId,
    pub(crate) generation: FileGeneration,
    pub(crate) reader: Arc<PositionedReader>,
    pub(crate) encoding: ResolvedEncoding,
    pub(crate) findings: Arc<Findings>,
    input: SearchInput,
    epoch: Option<RequestEpoch>,
    stage: SearchStage,
    is_stale: bool,
    current: Option<SearchMatch>,
    notice: Option<StepNotice>,
    /// Where the user was at the start, until the first match is shown.
    pub(crate) waits_from: Option<WaitsFrom>,
    /// Whether the columns of the current match still have to come into view.
    reveals: bool,
    texts: ListTexts<u64, ResultText>,
    marks: RowMarks<Range<usize>>,
}

/// How far a search is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SearchStage {
    /// It runs.
    Running,
    /// Every line was searched.
    Complete(SearchSummary),
    /// The user stopped it, or the file it read is not the current one any
    /// more.
    Stopped,
    /// The pattern is not valid, or the file could not be read.
    Failed(String),
}

/// The numbers of a search at one moment.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SearchTotals {
    /// Matches in the list.
    pub kept: u64,
    /// Every match found so far.
    pub found: u64,
    /// "Showing N of M", if not all are in the list.
    pub notice: Option<CapNotice>,
    /// Bytes searched so far.
    pub searched_bytes: u64,
    /// Bytes to search: the length of the file when the search began.
    pub total_bytes: u64,
}

/// The place of the view when a search began.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct WaitsFrom {
    pub(crate) from: ByteOffset,
    /// The first row then; `None` if the view followed the newest line.
    pub(crate) top: Option<ByteOffset>,
}

impl ActiveSearch {
    pub(crate) fn new(
        source: SourceId,
        generation: FileGeneration,
        reader: Arc<PositionedReader>,
        encoding: ResolvedEncoding,
        findings: Arc<Findings>,
        input: SearchInput,
        waits_from: WaitsFrom,
    ) -> Self {
        Self {
            source,
            generation,
            reader,
            encoding,
            findings,
            input,
            epoch: None,
            stage: SearchStage::Running,
            is_stale: false,
            current: None,
            notice: None,
            waits_from: Some(waits_from),
            reveals: false,
            texts: ListTexts::default(),
            marks: RowMarks::default(),
        }
    }

    /// The file that is searched.
    pub fn source(&self) -> SourceId {
        self.source
    }

    /// Its generation. The results mean nothing in another one.
    pub fn generation(&self) -> FileGeneration {
        self.generation
    }

    /// What is searched for.
    pub fn input(&self) -> &SearchInput {
        &self.input
    }

    /// Tells it from every other search. `None` if it could not start.
    pub fn epoch(&self) -> Option<RequestEpoch> {
        self.epoch
    }

    /// How far it is.
    pub fn stage(&self) -> &SearchStage {
        &self.stage
    }

    /// Whether the file was rotated, replaced or truncated since: the results
    /// are of the old one, and nothing goes to them.
    pub fn is_stale(&self) -> bool {
        self.is_stale
    }

    /// The numbers now.
    pub fn totals(&self) -> SearchTotals {
        let found = self.findings.lock();
        SearchTotals {
            kept: found.results.shown(),
            found: found.results.total(),
            notice: found.results.notice(),
            searched_bytes: found.searched_bytes,
            total_bytes: found.total_bytes,
        }
    }

    /// The match that the user is at.
    pub fn current(&self) -> Option<SearchMatch> {
        self.current
    }

    /// Its place in the list.
    pub fn current_index(&self) -> Option<u64> {
        let found = self.current?;
        let source = self.source;
        let results = &self.findings.lock().results;
        results.position_of(&SourceMatch { source, found })
    }

    /// The match at `index` in the list, from 0.
    pub fn result(&self, index: u64) -> Option<SearchMatch> {
        let found = self.findings.lock().results.get(index)?;
        Some(found.found)
    }

    /// The text of the result at `index`, or why it cannot be read. `None`
    /// until a task has read it
    /// ([`Workbench::read_results`](crate::Workbench::read_results)).
    pub fn text(&self, index: u64) -> Option<&Result<ResultText, String>> {
        self.texts.get(&index)
    }

    /// Whether a task reads texts of results.
    pub fn is_reading_texts(&self) -> bool {
        self.texts.is_waiting()
    }

    /// What to say about the last step.
    pub fn notice(&self) -> Option<StepNotice> {
        self.notice
    }

    /// Finds what to mark in the rows of `window`. Returns whether some are
    /// left for the next frame.
    pub fn mark_rows(&mut self, window: &[RowSlot<'_>]) -> bool {
        let marker = self.findings.lock().marker.clone();
        marker.is_some_and(|marker| {
            self.marks.update(window, |text| {
                let ranges = marker.ranges_in(text).into_iter();
                ranges.map(|(_, range)| range).collect()
            })
        })
    }

    /// The places in the text of `row` to mark, after
    /// [`mark_rows`](Self::mark_rows).
    pub fn marks_in(&self, row: &Row) -> &[Range<usize>] {
        self.marks.of(row)
    }

    /// Whether the columns of the current match still have to come into view.
    pub fn reveals(&self) -> bool {
        self.reveals
    }

    /// They did, or the user looks at something else.
    pub fn revealed(&mut self) {
        self.reveals = false;
    }

    pub(crate) fn started(&mut self, epoch: RequestEpoch) {
        self.epoch = Some(epoch);
    }

    pub(crate) fn ended(&mut self, stage: SearchStage) {
        self.stage = stage;
    }

    /// The file is another one now.
    pub(crate) fn make_stale(&mut self) {
        self.is_stale = true;
        self.waits_from = None;
        self.notice = None;
        if self.stage == SearchStage::Running {
            self.stage = SearchStage::Stopped;
        }
    }

    /// The match that the user goes to from `from`, and takes it as the
    /// current one.
    pub(crate) fn step(&mut self, from: StepFrom, way: Step) -> Option<SearchMatch> {
        self.waits_from = None;
        if self.is_stale {
            self.notice = Some(StepNotice::Stale);
            return None;
        }
        let (found, notice) = {
            let found = self.findings.lock();
            let known = match &self.stage {
                SearchStage::Running => Known::SoFar,
                SearchStage::Complete(_) if found.results.notice().is_none() => Known::All,
                _ => Known::Part,
            };
            step(&found.results, self.source, known, from, way)
        };
        self.notice = notice;
        if let Some(found) = found {
            self.set_current(found);
        }
        found
    }

    /// The same for the result at `index`.
    pub(crate) fn pick(&mut self, index: u64) -> Option<SearchMatch> {
        self.waits_from = None;
        self.notice = self.is_stale.then_some(StepNotice::Stale);
        let found = self.result(index).filter(|_| !self.is_stale)?;
        self.set_current(found);
        Some(found)
    }

    /// The first match from where the user was at the start, once it is
    /// known.
    pub(crate) fn first_match(&mut self) -> Option<SearchMatch> {
        let waits = self.waits_from?;
        let from = StepFrom::Place(waits.from);
        if self.stage == SearchStage::Running {
            let is_found = {
                let found = self.findings.lock();
                let way = Step::Next;
                step(&found.results, self.source, Known::SoFar, from, way).0
            };
            is_found?;
        } else if matches!(self.stage, SearchStage::Failed(_)) {
            self.waits_from = None;
            return None;
        }
        self.step(from, Step::Next)
    }

    /// The results that the list needs the text of now.
    pub(crate) fn want_texts(&mut self, shown: Range<u64>) -> Option<Vec<(u64, SearchMatch)>> {
        if self.is_stale {
            return None;
        }
        let end = shown.end.min(self.totals().kept);
        let shown: Vec<u64> = (shown.start.min(end)..end).collect();
        let around = shown.len() as u64;
        let near = end.saturating_sub(2 * around)..end.saturating_add(around);
        let indexes = self.texts.want(&shown, &near.collect::<Vec<_>>())?;
        let found = self.findings.lock();
        let matches = indexes.into_iter().filter_map(|index| {
            let found = found.results.get(index)?;
            Some((index, found.found))
        });
        Some(matches.collect())
    }

    pub(crate) fn take_texts(&mut self, texts: Vec<(u64, Result<ResultText, String>)>) {
        self.texts.take(texts);
    }

    fn set_current(&mut self, found: SearchMatch) {
        self.current = Some(found);
        self.reveals = true;
    }
}
