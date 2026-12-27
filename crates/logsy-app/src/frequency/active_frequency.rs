//! The Events chart: how far counting is, the counts, which
//! sources are in them, how those changed since, and what is in view.

use std::collections::BTreeMap;
use std::ops::Range;

use logsy_analytics::EventFrequency;
use logsy_model::SourceId;
use logsy_parser::{TimeRange, UntimedCounts};

use super::frequency_count::Counted;
use super::{BucketValues, FrequencyShape, TopOccurrences};
use crate::chart::{ChartSelection, ChartWindow};
use crate::chart_export::next_revision;
use crate::{FailedSource, Freshness, LeftOutSource, Progress, ReadingChoiceError, SourceRead};

/// How far the count is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FrequencyStage {
    /// Not counted: it was not shown, sources are still being opened,
    /// or no source has a profile.
    Waiting,
    /// A task reads the sources.
    Counting,
    /// The counts are there.
    Counted,
    /// The user stopped it. It is not started again by itself.
    Cancelled,
    /// It could not be counted.
    Failed(String),
}

/// The Events chart.
#[derive(Debug)]
pub struct ActiveFrequency {
    pub(crate) stage: FrequencyStage,
    pub(crate) progress: Progress,
    pub(crate) counted: Option<Counted>,
    pub(crate) freshness: BTreeMap<SourceId, Freshness>,
    /// Which reading it shows, for an export: new with every one.
    pub(crate) revision: u64,
    window: ChartWindow,
    selection: ChartSelection,
    shape: FrequencyShape,
    /// The ranks of the top values in view and those chosen.
    ranks: (ChartWindow, ChartSelection),
}

impl ActiveFrequency {
    pub(crate) fn new() -> Self {
        Self {
            stage: FrequencyStage::Waiting,
            progress: Progress {
                completed: 0,
                total: None,
            },
            counted: None,
            freshness: BTreeMap::new(),
            revision: next_revision(),
            window: ChartWindow::whole(0),
            selection: ChartSelection::default(),
            shape: FrequencyShape::default(),
            ranks: (ChartWindow::whole(0), ChartSelection::default()),
        }
    }

    /// Takes over a count: all of it in view, nothing selected.
    pub(crate) fn take(&mut self, counted: Counted) {
        self.revision = next_revision();
        let buckets = counted
            .frequency
            .as_ref()
            .map_or(0, |one| one.buckets().len());
        self.window = ChartWindow::whole(buckets);
        self.selection = ChartSelection::default();
        self.counted = Some(counted);
        self.stage = FrequencyStage::Counted;
        let ranks = self
            .top()
            .and_then(|top| top.as_ref().ok())
            .map_or(0, |top| top.values().entries().len());
        self.ranks = (ChartWindow::whole(ranks), ChartSelection::default());
    }

    /// What the chart shows. Its shape needs no reading: the top values are
    /// counted once a field is given.
    pub fn shape(&self) -> FrequencyShape {
        self.shape
    }

    /// Shows `shape`.
    pub fn set_shape(&mut self, shape: FrequencyShape) {
        self.shape = shape;
    }

    /// The ranks of the top values in view and those chosen.
    pub fn ranks_view(&self) -> (ChartWindow, ChartSelection) {
        self.ranks
    }

    /// Keeps the ranks in view and those chosen.
    pub fn set_ranks_view(&mut self, window: ChartWindow, selection: ChartSelection) {
        self.ranks = (window, selection);
    }

    /// How far it is.
    pub fn stage(&self) -> &FrequencyStage {
        &self.stage
    }

    /// The bytes read and to read, over both passes when the whole time is
    /// counted.
    pub fn progress(&self) -> Progress {
        self.progress
    }

    /// The top occurrences of the field the count was asked for with, if one
    /// was; why there are none in words.
    pub fn top(&self) -> Option<&Result<TopOccurrences, String>> {
        self.counted.as_ref()?.top.as_ref()
    }

    /// The counts, once there; `None` too if no event had a usable time.
    pub fn frequency(&self) -> Option<&EventFrequency> {
        self.counted.as_ref()?.frequency.as_ref()
    }

    /// Whether the count is there and found no event with a usable time, so
    /// that there are no buckets.
    pub fn has_no_times(&self) -> bool {
        self.counted
            .as_ref()
            .is_some_and(|counted| counted.frequency.is_none())
    }

    /// Whether a query was counted.
    pub fn has_query(&self) -> bool {
        self.counted
            .as_ref()
            .is_some_and(|counted| counted.query.is_some())
    }

    /// The sources that were not read: not open, or without a usable
    /// choice of profile and zone.
    pub fn left_out(&self) -> &[LeftOutSource] {
        self.counted
            .as_ref()
            .map_or(&[], |counted| counted.left_out.as_slice())
    }

    /// The sources whose reading failed; the counts hold none of their
    /// events.
    pub fn failed(&self) -> &[FailedSource] {
        self.counted
            .as_ref()
            .map_or(&[], |counted| counted.failed.as_slice())
    }

    /// The events of the counted sources that have no place on the
    /// timeline, also when no event has one; `None` before a count.
    pub fn untimed(&self) -> Option<UntimedCounts> {
        self.counted.as_ref().map(|counted| counted.untimed)
    }

    /// The counted sources whose choice lacks what their times need to be
    /// placed, each with its id, its name and what it lacks.
    pub(crate) fn lacking(&self) -> impl Iterator<Item = (SourceId, &str, ReadingChoiceError)> {
        let read = self
            .counted
            .as_ref()
            .map_or(&[][..], |counted| &counted.read);
        SourceRead::lacking(read)
    }

    /// The sources in the counts, each with its name.
    pub(crate) fn counted_sources(&self) -> impl Iterator<Item = (SourceId, &str)> {
        let read = self.counted.iter().flat_map(|counted| counted.read.iter());
        read.map(|one| (one.source, one.label.as_str()))
    }

    /// How `source` changed since it was counted.
    pub fn freshness(&self, source: SourceId) -> Freshness {
        let changed = self.freshness.get(&source);
        changed.copied().unwrap_or(Freshness::Unchanged)
    }

    /// The numbers of `buckets`, summed; `None` without counts, for an empty
    /// range or one beyond the buckets.
    pub fn values(&self, buckets: Range<usize>) -> Option<BucketValues> {
        BucketValues::of(self.frequency()?, buckets, self.has_query())
    }

    /// The numbers of the selected buckets.
    pub fn selected_values(&self) -> Option<BucketValues> {
        self.values(self.selection.stretch()?)
    }

    /// The time of `buckets`, for a new count of it or a time filter.
    pub fn time_range(&self, buckets: Range<usize>) -> Option<TimeRange> {
        self.counted.as_ref()?.buckets?.time_range(buckets)
    }

    /// The buckets in view.
    pub fn window(&self) -> &ChartWindow {
        &self.window
    }

    /// The buckets in view, to zoom and pan.
    pub fn window_mut(&mut self) -> &mut ChartWindow {
        &mut self.window
    }

    /// The bucket under the cursor and the stretch.
    pub fn selection(&self) -> &ChartSelection {
        &self.selection
    }

    /// The bucket under the cursor and the stretch, to move them.
    pub fn selection_mut(&mut self) -> &mut ChartSelection {
        &mut self.selection
    }
}
