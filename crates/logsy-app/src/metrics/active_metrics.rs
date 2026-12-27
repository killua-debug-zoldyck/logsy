//! The Metrics chart of its tab: how far reading is, the series, which
//! sources are in them, how those changed since, what it shows of them, and
//! what is in view.

use std::collections::BTreeMap;
use std::ops::Range;

use logsy_analytics::QuantileLabel;
use logsy_model::SourceId;
use logsy_parser::{TimeRange, UntimedCounts};

use super::metrics_read::Charted;
use super::{ChartedSeries, MetricLine, MetricsShape, SeriesDistribution, SeriesProblem};
use crate::chart::{ChartSelection, ChartWindow};
use crate::chart_export::next_revision;
use crate::{
    FailedSource, Freshness, LeftOutSource, Progress, ReadingChoiceError, SourceRead, TabId,
};

/// How far reading the metrics is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MetricsStage {
    /// Not read: its tab was not shown, it has no metric, sources are still
    /// being opened, or no source has a profile.
    Waiting,
    /// A task reads the sources.
    Reading,
    /// The series are there.
    Read,
    /// The user stopped it. It is not started again by itself.
    Cancelled,
    /// A metric cannot be used; nothing was read.
    Invalid(SeriesProblem),
    /// It could not be read.
    Failed(String),
}

/// The Metrics chart of one tab.
#[derive(Debug)]
pub struct ActiveMetrics {
    pub(crate) tab: TabId,
    pub(crate) stage: MetricsStage,
    pub(crate) progress: Progress,
    pub(crate) charted: Option<Charted>,
    pub(crate) freshness: BTreeMap<SourceId, Freshness>,
    /// Which reading it shows, for an export: new with every one.
    pub(crate) revision: u64,
    /// Whether the last reading that was asked for reads the distributions.
    pub(crate) reads_distributions: bool,
    line: MetricLine,
    shape: MetricsShape,
    /// The series whose distribution is shown.
    shown_series: usize,
    window: ChartWindow,
    selection: ChartSelection,
    /// The value bins in view and those chosen, of the shown series.
    bins: (ChartWindow, ChartSelection),
}

impl ActiveMetrics {
    pub(crate) fn new(tab: TabId) -> Self {
        Self {
            tab,
            stage: MetricsStage::Waiting,
            progress: Progress {
                completed: 0,
                total: None,
            },
            charted: None,
            freshness: BTreeMap::new(),
            revision: next_revision(),
            reads_distributions: false,
            line: MetricLine::default(),
            shape: MetricsShape::default(),
            shown_series: 0,
            window: ChartWindow::whole(0),
            selection: ChartSelection::default(),
            bins: (ChartWindow::whole(0), ChartSelection::default()),
        }
    }

    /// Takes over the series: all of them in view, nothing selected. What
    /// is drawn of them and the shown series stay, if it is still there.
    pub(crate) fn take(&mut self, charted: Charted) {
        self.revision = next_revision();
        let buckets = charted.buckets.map_or(0, |buckets| buckets.len());
        self.window = ChartWindow::whole(buckets);
        self.selection = ChartSelection::default();
        self.progress = charted.progress;
        self.charted = Some(charted);
        self.stage = MetricsStage::Read;
        if self.shown_series >= self.series().len() {
            self.shown_series = 0;
        }
        self.show_all_bins();
    }

    /// All bins of the shown series in view, none chosen.
    fn show_all_bins(&mut self) {
        let bins = self
            .distribution()
            .map_or(0, |one| one.histogram().bins().len());
        self.bins = (ChartWindow::whole(bins), ChartSelection::default());
    }

    /// Which reading it shows: new with every one.
    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// What it shows of the series.
    pub fn shape(&self) -> MetricsShape {
        self.shape
    }

    /// Shows `shape`; reading the distributions, if it needs them, is the
    /// workbench's ([`Workbench::set_metrics_shape`](crate::Workbench::set_metrics_shape)).
    pub(crate) fn set_shape(&mut self, shape: MetricsShape) {
        self.shape = shape;
    }

    /// The series whose distribution is shown.
    pub fn shown_series(&self) -> usize {
        self.shown_series
    }

    /// Shows the distribution of series `series`, with all its bins in view;
    /// one beyond the series is not taken.
    pub fn show_series(&mut self, series: usize) {
        if series < self.series().len() && series != self.shown_series {
            self.shown_series = series;
            self.show_all_bins();
        }
    }

    /// The distribution of the shown series, if it was read and it has one.
    pub fn distribution(&self) -> Option<&SeriesDistribution> {
        let series = self.series().get(self.shown_series)?;
        series.distribution()?.as_ref().ok()
    }

    /// The value bins in view and those chosen.
    pub fn bins_view(&self) -> (ChartWindow, ChartSelection) {
        self.bins
    }

    /// Keeps the bins in view and those chosen, after zooming, panning or
    /// choosing.
    pub fn set_bins_view(&mut self, window: ChartWindow, selection: ChartSelection) {
        self.bins = (window, selection);
    }

    /// Its tab.
    pub fn tab(&self) -> TabId {
        self.tab
    }

    /// How far it is.
    pub fn stage(&self) -> &MetricsStage {
        &self.stage
    }

    /// The bytes read and to read, over every pass: one for the time of the
    /// events when no range is given, and one per metric.
    pub fn progress(&self) -> Progress {
        self.progress
    }

    /// The series, one per metric, once read.
    pub fn series(&self) -> &[ChartedSeries] {
        self.charted
            .as_ref()
            .map_or(&[], |charted| charted.series.as_slice())
    }

    /// The number of time buckets, the same for every series.
    pub fn bucket_count(&self) -> usize {
        let buckets = self.charted.as_ref().and_then(|charted| charted.buckets);
        buckets.map_or(0, |buckets| buckets.len())
    }

    /// Whether the series were read and no event had a usable time, so that
    /// there are no buckets.
    pub fn has_no_times(&self) -> bool {
        self.charted
            .as_ref()
            .is_some_and(|charted| charted.buckets.is_none())
    }

    /// The sources that were not read: not open, or without a usable
    /// choice of profile and zone.
    pub fn left_out(&self) -> &[LeftOutSource] {
        self.charted
            .as_ref()
            .map_or(&[], |charted| charted.left_out.as_slice())
    }

    /// The events of the read sources that have no place on the timeline,
    /// when no event has one; `None` otherwise, since each series then says
    /// how many of its records have none.
    pub fn untimed(&self) -> Option<UntimedCounts> {
        let charted = self.charted.as_ref()?;
        charted.buckets.is_none().then_some(charted.untimed)
    }

    /// The read sources whose choice lacks what their times need to be
    /// placed, each with its id, its name and what it lacks.
    pub(crate) fn lacking(&self) -> impl Iterator<Item = (SourceId, &str, ReadingChoiceError)> {
        let read = self
            .charted
            .as_ref()
            .map_or(&[][..], |charted| &charted.read);
        SourceRead::lacking(read)
    }

    /// The sources whose reading failed; no series holds their values.
    pub fn failed(&self) -> &[FailedSource] {
        self.charted
            .as_ref()
            .map_or(&[], |charted| charted.failed.as_slice())
    }

    /// How `source` changed since it was read.
    pub fn freshness(&self, source: SourceId) -> Freshness {
        let changed = self.freshness.get(&source);
        changed.copied().unwrap_or(Freshness::Unchanged)
    }

    /// What the line of each series goes through.
    pub fn line(&self) -> MetricLine {
        self.line
    }

    /// Draws `line`; nothing is read again.
    pub fn set_line(&mut self, line: MetricLine) {
        self.line = line;
    }

    /// The value that `line` of series `series` goes through in `bucket`:
    /// its mean or a percentile; `None` for an empty bucket, for the values,
    /// which are the series' points, and beyond the series or buckets.
    pub fn line_value(&self, series: usize, bucket: usize, line: MetricLine) -> Option<f64> {
        let summary = self.series().get(series)?.summary().buckets().get(bucket)?;
        match line.quantile() {
            Some(quantile) => summary.quantile(quantile),
            None if line == MetricLine::Mean => summary.stats().mean(),
            None => None,
        }
    }

    /// The percentile that `line` asks for of series `series` in `bucket`,
    /// with its method and error bound; `None` if `line` is no percentile,
    /// the bucket is empty, or beyond the series or buckets.
    pub fn percentile(
        &self,
        series: usize,
        bucket: usize,
        line: MetricLine,
    ) -> Option<(f64, QuantileLabel)> {
        let summary = self.series().get(series)?.summary().buckets().get(bucket)?;
        let value = summary.quantile(line.quantile()?)?;
        Some((value, summary.quantile_label()))
    }

    /// The time of `buckets`, for a new reading of it or a time filter.
    pub fn time_range(&self, buckets: Range<usize>) -> Option<TimeRange> {
        self.charted.as_ref()?.buckets?.time_range(buckets)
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
