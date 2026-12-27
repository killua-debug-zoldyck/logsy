//! The records behind part of the Events or Metrics chart: finding them,
//! the texts of those in view, and going to one. Its threads are its own,
//! so that finding holds up neither counting nor the timeline.

use std::ops::Range;
use std::sync::Arc;

use logsy_analytics::{DrillDownOutcome, FrozenSources};
use logsy_parser::{ProfileLimits, TimeRange};

use super::event_jump::JumpFrom;
use crate::chart_records::{RecordPart, RecordsFound, RecordsRequest, find};
use crate::timeline::{RowSource, RowTexts, read_texts};
use crate::{
    ChartRecords, FailedSource, Orchestrator, OrchestratorConfig, OrchestratorError, RecordsStage,
    SourceRead, TaskOutcome, TaskUpdate, UpdateKind, UpdateSignal, ViewId, Workbench,
};

/// Two, so that the texts of the records seldom wait for a search that
/// reads every source.
const WORKERS: usize = 2;
/// Requests that can wait: one that replaces one that still ends, and the
/// same for texts.
const WAITING_TASKS: usize = 4;
/// Answers that can wait.
const WAITING_ANSWERS: usize = 8;

const FIND: ViewId = ViewId::from_raw(0);
const TEXTS: ViewId = ViewId::from_raw(1);

/// What a task of the list answers with.
pub(super) enum RecordsAnswer {
    Found(RecordsFound),
    Texts(RowTexts),
}

/// The records and their threads.
pub(super) struct Listing {
    pub(super) tasks: Orchestrator<RecordsAnswer>,
    current: Option<ChartRecords>,
}

impl Listing {
    pub(super) fn start(signal: Arc<UpdateSignal>) -> Result<Self, OrchestratorError> {
        let config = OrchestratorConfig::new(WORKERS, WAITING_TASKS, WAITING_ANSWERS)?;
        Ok(Self {
            tasks: Orchestrator::start_waking(config, signal)?,
            current: None,
        })
    }

    pub(super) fn shutdown(self) {
        self.tasks.shutdown();
    }
}

/// What part of a chart, with what the chart has of it.
struct Asked {
    of: String,
    part: RecordPart,
    time: TimeRange,
    expected: u64,
    read: Vec<SourceRead>,
    frozen: Arc<FrozenSources>,
}

/// The records behind part of a chart. There is one list at a time.
impl Workbench {
    /// Lists, in a task, every event that the Events chart counts in
    /// `buckets`. Nothing is done without counts or for buckets that are not
    /// there. A list that is being found is replaced.
    pub fn list_event_records(&mut self, buckets: Range<usize>) {
        let Some(active) = self.counting.current.as_ref() else {
            return;
        };
        let Some(counted) = &active.counted else {
            return;
        };
        let (Some(values), Some(time)) =
            (active.values(buckets.clone()), active.time_range(buckets))
        else {
            return;
        };
        let asked = Asked {
            of: "Events".to_owned(),
            part: RecordPart::Events(time),
            time,
            expected: values.total,
            read: counted.read.clone(),
            frozen: Arc::clone(&counted.frozen),
        };
        self.find_records(asked);
    }

    /// Lists, in a task, the records of every value of series `series` of
    /// the Metrics chart in `buckets`. Nothing is done without series or for
    /// a series or buckets that are not there.
    pub fn list_series_records(&mut self, series: usize, buckets: Range<usize>) {
        let Some(active) = self.charting.current.as_ref() else {
            return;
        };
        let Some(charted) = &active.charted else {
            return;
        };
        let Some(one) = charted.series.get(series) else {
            return;
        };
        let (Some(summaries), Some(time)) = (
            one.summary.buckets().get(buckets.clone()),
            active.time_range(buckets),
        ) else {
            return;
        };
        let expected = summaries
            .iter()
            .map(|bucket| bucket.stats().count())
            .fold(0, u64::saturating_add);
        // The sources whose values are in the series.
        let read = charted.read.iter().filter(|read| {
            let left = one.not_applied.iter();
            !left.map(|left| left.source).any(|left| left == read.source)
        });
        let asked = Asked {
            of: one.name.clone(),
            part: RecordPart::Samples(time, one.spec.clone()),
            time,
            expected,
            read: read.cloned().collect(),
            frozen: Arc::clone(&charted.frozen),
        };
        self.find_records(asked);
    }

    fn find_records(&mut self, asked: Asked) {
        // Nothing more is taken from the old tasks, even if this one is
        // refused.
        self.listing.tasks.close_view(FIND);
        self.listing.tasks.close_view(TEXTS);
        let sources = self.sources_to_read().into_iter().filter_map(|mut source| {
            let read = asked
                .read
                .iter()
                .find(|read| read.source == source.source)?;
            source.reading = read.reading.clone();
            Some(source)
        });
        let request = RecordsRequest {
            frozen: asked.frozen,
            sources: sources.collect(),
            part: asked.part,
            expected: asked.expected,
            search: self.config.timeline.search,
            profiles: ProfileLimits::default(),
            regex: self.config.search.regex,
        };
        let mut records = ChartRecords::finding(asked.of, asked.time, asked.expected, asked.read);
        let submitted = self.listing.tasks.submit(FIND, move |context| {
            let found = find(request, context.cancellation_token());
            TaskOutcome::Completed(RecordsAnswer::Found(found))
        });
        if let Err(error) = submitted {
            records.stage = RecordsStage::Failed(error.to_string());
        }
        self.listing.current = Some(records);
        self.signal.updated();
    }

    /// The records of the part of a chart that was asked for last.
    pub fn chart_records(&self) -> Option<&ChartRecords> {
        self.listing.current.as_ref()
    }

    /// Stops finding the records. It does not start again by itself.
    pub fn cancel_chart_records(&mut self) {
        let current = self.listing.current.as_mut();
        if let Some(current) = current.filter(|one| one.stage == RecordsStage::Finding) {
            current.stage = RecordsStage::Cancelled;
            self.listing.tasks.close_view(FIND);
            self.signal.updated();
        }
    }

    /// Drops the records, and stops finding them.
    pub fn close_chart_records(&mut self) {
        self.listing.tasks.close_view(FIND);
        self.listing.tasks.close_view(TEXTS);
        self.listing.current = None;
        self.signal.updated();
    }

    /// Reads the text of the records `shown`, in a task, as far as it is not
    /// there yet. [`ChartRecords::text`] has it later. Call it in every frame
    /// with what the list shows.
    pub fn read_chart_records(&mut self, shown: Range<usize>) {
        let Some(current) = &self.listing.current else {
            return;
        };
        let rows = shown.start..shown.end.min(current.records().len());
        let readable: Vec<_> = rows.filter_map(|row| self.record_source(row)).collect();
        let Some(current) = &mut self.listing.current else {
            return;
        };
        let indexes: Vec<_> = readable.iter().map(|one| one.row).collect();
        let Some(wanted) = current.texts.want(&indexes, &[]) else {
            return;
        };
        let wanted: Vec<_> = readable
            .into_iter()
            .filter(|one| wanted.contains(&one.row))
            .collect();
        let limit = self.config.search.text;
        let submitted = self.listing.tasks.submit(TEXTS, move |context| {
            match read_texts(&wanted, limit, context.cancellation_token()) {
                Some(texts) => TaskOutcome::Completed(RecordsAnswer::Texts(texts)),
                None => TaskOutcome::Cancelled,
            }
        });
        if submitted.is_err() {
            // Ask again in the next frame.
            if let Some(current) = &mut self.listing.current {
                current.texts.take(Vec::new());
            }
            self.signal.updated();
        }
    }

    /// What it takes to read the text of record `row`, if its file is still
    /// the one it was found in.
    fn record_source(&self, row: usize) -> Option<RowSource> {
        let record = *self.listing.current.as_ref()?.records().get(row)?;
        let provenance = record.provenance();
        let file = self.session.source(provenance.source())?.file()?;
        (file.generation == provenance.generation()).then(|| RowSource {
            row,
            reader: Arc::clone(&file.reader),
            encoding: file.encoding,
            span: record.span(),
        })
    }

    /// Goes to the line of record `index` in a tab of its source.
    /// [`take_jump_notice`](Self::take_jump_notice) says why if that cannot
    /// be done.
    pub fn go_to_chart_record(&mut self, index: usize) {
        let current = self.listing.current.as_ref();
        if let Some(record) = current.and_then(|current| current.records().get(index).copied()) {
            self.go_to_event(record, JumpFrom::Chart);
        }
    }

    /// Takes over what the tasks found, and says how the sources changed.
    pub(super) fn poll_chart_records(&mut self) {
        for _ in 0..WAITING_ANSWERS {
            let Some(update) = self.listing.tasks.try_next_update() else {
                break;
            };
            self.take_records(update);
        }
        let Some(current) = &mut self.listing.current else {
            return;
        };
        for read in &current.read {
            let (freshness, _) = read.freshness(&self.session, &self.sources);
            current.freshness.insert(read.source, freshness);
        }
    }

    fn take_records(&mut self, update: TaskUpdate<RecordsAnswer>) {
        let Some(current) = &mut self.listing.current else {
            return;
        };
        let UpdateKind::Finished(outcome) = update.kind else {
            return;
        };
        if update.view == TEXTS {
            match outcome {
                TaskOutcome::Completed(RecordsAnswer::Texts(texts)) => current.texts.take(texts),
                _ => current.texts.take(Vec::new()),
            }
            return;
        }
        current.stage = match outcome {
            TaskOutcome::Completed(RecordsAnswer::Found(found)) => match found {
                Ok(DrillDownOutcome::Found(found)) => {
                    current.found = found;
                    RecordsStage::Found
                }
                Ok(DrillDownOutcome::SourcesChanged(changed)) => RecordsStage::Changed(
                    changed
                        .into_iter()
                        .map(|(source, change)| FailedSource {
                            source,
                            label: current.source_label(source).to_owned(),
                            reason: change.to_string(),
                        })
                        .collect(),
                ),
                Ok(DrillDownOutcome::CountDiffers { expected, found }) => {
                    RecordsStage::CountDiffers { expected, found }
                }
                Ok(DrillDownOutcome::Cancelled) => RecordsStage::Cancelled,
                Err(why) => RecordsStage::Failed(why),
            },
            TaskOutcome::Completed(RecordsAnswer::Texts(_)) => return,
            TaskOutcome::Panicked => RecordsStage::Failed(
                "Logsy failed while it looked for the records; the console has the details"
                    .to_owned(),
            ),
            TaskOutcome::Cancelled => RecordsStage::Cancelled,
        };
    }
}
