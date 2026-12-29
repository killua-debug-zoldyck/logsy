//! The task that reads the metrics of the chosen sources for the Metrics
//! chart: which sources, the buckets, and each metric's series.

use std::collections::BTreeSet;
use std::ops::ControlFlow;
use std::sync::Arc;

use logsy_analytics::{
    AggregationLimits, ExtremaDownsampler, FrozenSources, MetricAggregator, MetricCounts,
    MetricDefinition, MetricSourceError, MetricSourceOutcome, MetricSourceReport, MetricSpec,
    TimeBuckets, TimedSource, extract_metric,
};
use logsy_model::{CancellationToken, SourceId};
use logsy_parser::{ProfileLimits, SearchConfig, TimeRange, Unit, UntimedCounts};
use logsy_search::RegexLimits;

use super::distribution_read::{Values, read_distribution};
use super::read_so_far::ReadSoFar;
use super::{ChartedSeries, SeriesProblem};
use crate::chart::{CHOSEN_BUCKETS, Span, choose_buckets};
use crate::source_reading::{
    Passes, Readable, SourceToRead, failure, frozen_extent, read_of, read_sources, take_failures,
    timed,
};
use crate::{FailedSource, LeftOutSource, Progress, SourceRead};

/// The most metrics a chart draws: one per chart-series colour, marker and
/// line pattern of the design system. **Provisional**.
pub const MAX_SERIES: usize = 6;

/// Progress is told after this many values: often enough for the bar,
/// rarely enough not to fill the queue of answers, which drops progress when
/// it is full. The answer carries the progress at its end.
pub(super) const PROGRESS_EVERY: u64 = 1_024;

/// Everything a reading needs, so that it can run on a worker.
pub(crate) struct MetricsRequest {
    /// In the order of the session.
    pub(crate) sources: Vec<SourceToRead>,
    /// The sources to read; `None` for all.
    pub(crate) chosen: Option<BTreeSet<SourceId>>,
    pub(crate) series: Vec<MetricSpec>,
    /// The range; `None` for the whole time of the events.
    pub(crate) range: Option<TimeRange>,
    pub(crate) search: SearchConfig,
    pub(crate) profiles: ProfileLimits,
    pub(crate) regex: RegexLimits,
    pub(crate) buckets: AggregationLimits,
    /// Whether the distribution of each series is read too: one
    /// more pass per metric.
    pub(crate) distributions: bool,
}

/// The series with what they were made from. It holds the frozen sources,
/// which keep a handle per source open, so that the records behind any
/// point can be found again; drop it on a worker. A task that finds
/// records holds them too, until it ends.
#[derive(Debug)]
pub(crate) struct Charted {
    /// `None` if no event had a usable time, so there are no buckets.
    pub(crate) buckets: Option<TimeBuckets>,
    /// One per metric, in order; none without buckets.
    pub(crate) series: Vec<ChartedSeries>,
    /// The events of the read sources that have no place on the timeline, as
    /// the pass over the time of the events found them; all zero if a range
    /// was given, so that there was no such pass.
    pub(crate) untimed: UntimedCounts,
    pub(crate) left_out: Vec<LeftOutSource>,
    pub(crate) failed: Vec<FailedSource>,
    /// The sources read, as they were frozen.
    pub(crate) read: Vec<SourceRead>,
    /// The bytes read over every pass. The task's last report of progress
    /// can be dropped when the queue of answers is full; this cannot.
    pub(crate) progress: Progress,
    /// Every source that was frozen, also one that failed later.
    pub(crate) frozen: Arc<FrozenSources>,
}

/// Why nothing was read.
#[derive(Debug)]
pub(crate) enum MetricsProblem {
    /// A metric cannot be used: the form shows it beside its input.
    Series(SeriesProblem),
    /// Something else, in words.
    Other(String),
}

/// What the task answers with: `None` if it was cancelled.
pub(crate) type MetricsAnswer = Result<Option<Charted>, MetricsProblem>;

/// Checks the metrics, compiles them and the profiles, freezes the chosen
/// sources that can be read, finds the time of their events if no range is
/// given, and reads each metric into the buckets.
///
/// A source that fails to be read is left out, and what was read with it is
/// read again without it, so that no number holds half a source: at most
/// once per source in each pass. A source that a metric does not apply to
/// is listed with that metric and not read for it. `progress` is told the
/// bytes read over all passes.
///
/// # Errors
///
/// Returns why nothing can be read: a metric or the range cannot be used.
pub(crate) fn run(
    request: MetricsRequest,
    cancel: &CancellationToken,
    mut progress: impl FnMut(Progress),
) -> MetricsAnswer {
    if request.series.len() > MAX_SERIES {
        return Err(MetricsProblem::Other(format!(
            "at most {MAX_SERIES} metrics are charted at once; remove {}",
            request.series.len() - MAX_SERIES
        )));
    }
    let mut metrics = Vec::with_capacity(request.series.len());
    for (index, spec) in request.series.iter().enumerate() {
        let metric = MetricDefinition::new(spec, &request.regex);
        let metric = metric.map_err(|error| SeriesProblem::of(index, spec, &error));
        metrics.push(metric.map_err(MetricsProblem::Series)?);
    }
    let chosen = request.chosen;
    let sources = request.sources.into_iter().filter(|source| {
        chosen
            .as_ref()
            .is_none_or(|chosen| chosen.contains(&source.source))
    });
    let Some((readable, left_out)) = read_sources(sources.collect(), &request.profiles, cancel)
    else {
        return Ok(None);
    };
    let live: Vec<_> = readable.iter().map(timed).collect();
    let frozen = FrozenSources::freeze(&live);
    let mut failed: Vec<_> = frozen
        .failures()
        .iter()
        .map(|(source, error)| failure(&readable, *source, error))
        .collect();
    let mut inputs = frozen.inputs(&live);
    let reading = Reading {
        readable: &readable,
        search: &request.search,
        limits: &request.buckets,
        cancel,
        distributions: request.distributions,
    };
    let per_metric = if request.distributions { 2 } else { 1 };
    let planned = u64::try_from(metrics.len())
        .unwrap_or(u64::MAX)
        .saturating_mul(per_metric);
    let planned = planned.saturating_add(u64::from(request.range.is_none()));
    let mut passes = Passes::new(&inputs, planned, &mut progress);
    let mut untimed = UntimedCounts::default();
    let span = match request.range {
        Some(range) => Span::Range(range),
        None => {
            let extent = frozen_extent(
                &mut inputs,
                &readable,
                &request.search,
                &mut failed,
                cancel,
                &mut passes,
            );
            match extent {
                None => return Ok(None),
                Some((Some(extent), found)) => {
                    untimed = found;
                    Span::Events(extent)
                }
                Some((None, untimed)) => {
                    return Ok(Some(Charted {
                        buckets: None,
                        series: Vec::new(),
                        untimed,
                        read: read_of(&inputs, &readable),
                        progress: passes.now(),
                        left_out,
                        failed,
                        frozen: Arc::new(frozen),
                    }));
                }
            }
        }
    };
    let buckets =
        choose_buckets(span, &request.buckets, CHOSEN_BUCKETS).map_err(MetricsProblem::Other)?;
    let mut series = Vec::with_capacity(metrics.len());
    for (metric, spec) in metrics.iter().zip(&request.series) {
        let read = reading.series(metric, spec, buckets, &mut inputs, &mut failed, &mut passes);
        let Some(read) = read else {
            return Ok(None);
        };
        series.push(read);
    }
    Ok(Some(Charted {
        buckets: Some(buckets),
        series,
        untimed,
        read: read_of(&inputs, &readable),
        progress: passes.now(),
        left_out,
        failed,
        frozen: Arc::new(frozen),
    }))
}

/// What every series is read with.
struct Reading<'r> {
    readable: &'r [Readable],
    search: &'r SearchConfig,
    limits: &'r AggregationLimits,
    cancel: &'r CancellationToken,
    distributions: bool,
}

impl Reading<'_> {
    /// `metric`'s series over `buckets` from the `inputs` it applies to, or
    /// `None` if it was cancelled. A source that fails is moved from
    /// `inputs` to `failed`, so that later series do not read it either.
    fn series<P: FnMut(Progress)>(
        &self,
        metric: &MetricDefinition,
        spec: &MetricSpec,
        buckets: TimeBuckets,
        inputs: &mut Vec<TimedSource<'_>>,
        failed: &mut Vec<FailedSource>,
        passes: &mut Passes<'_, P>,
    ) -> Option<ChartedSeries> {
        let (mut applied, unit, mut not_applied) = self.applied(metric, inputs);
        // Those it does not apply to need no reading: they count as read.
        let skipped: Vec<_> = inputs
            .iter()
            .filter(|input| !applied.iter().any(|one| same(one, input)))
            .copied()
            .collect();
        passes.end_pass(&skipped);
        // Each round leaves out at least one source, or is the last.
        loop {
            let mut aggregator = MetricAggregator::new(buckets, self.limits);
            let mut downsampler = ExtremaDownsampler::new(buckets);
            let read = ReadSoFar::new(&applied);
            let mut values = 0u64;
            let reports = extract_metric(&applied, metric, self.search, self.cancel, |sample| {
                aggregator.add(&sample);
                downsampler.add(&sample);
                values = values.wrapping_add(1);
                if values.is_multiple_of(PROGRESS_EVERY) {
                    let event = sample.event.provenance();
                    passes.tell(read.at(event.source(), event.span().end().get()));
                }
                ControlFlow::Continue(())
            });
            passes.end_pass(&applied);
            if reports
                .iter()
                .any(|report| matches!(report.result, Ok(MetricSourceOutcome::Cancelled)))
            {
                return None;
            }
            let (read_failures, metric_failures) = split_failures(&reports);
            for (source, reason) in metric_failures {
                not_applied.push(failure(self.readable, source, &reason));
                applied.retain(|input| input.source.source != source);
            }
            if take_failures(&mut applied, read_failures, self.readable, failed) {
                let gone: BTreeSet<_> = failed.iter().map(|one| one.source).collect();
                inputs.retain(|input| !gone.contains(&input.source.source));
                passes.again(&applied);
                continue;
            }
            let summary = aggregator.finish();
            let distribution = if self.distributions {
                passes.end_pass(&skipped);
                let values = Values {
                    inputs: &applied,
                    metric,
                    search: self.search,
                    cancel: self.cancel,
                };
                Some(read_distribution(&values, &summary, buckets, passes)?)
            } else {
                None
            };
            return Some(ChartedSeries {
                name: spec.name.clone(),
                spec: spec.clone(),
                unit,
                summary,
                points: downsampler.finish(),
                counts: total_counts(&reports),
                not_applied,
                distribution,
            });
        }
    }

    /// The `inputs` that `metric` applies to, the unit of its values, and
    /// those it does not apply to with why. Its unit is that of the first
    /// source it applies to; a source with another is not read for it.
    fn applied<'i>(
        &self,
        metric: &MetricDefinition,
        inputs: &[TimedSource<'i>],
    ) -> (Vec<TimedSource<'i>>, Option<Unit>, Vec<FailedSource>) {
        let mut applied = Vec::new();
        let mut unit = None;
        let mut not_applied = Vec::new();
        for input in inputs {
            let source = input.source.source;
            let resolved = match metric.resolve(input.source.profile) {
                Ok(resolved) => resolved,
                Err(error) => {
                    not_applied.push(failure(self.readable, source, &error));
                    continue;
                }
            };
            let first = *unit.get_or_insert(resolved.unit());
            if resolved.unit() != first {
                let reason = format!(
                    "its values are in {}, and those of the other sources in {}",
                    unit_name(resolved.unit()),
                    unit_name(first)
                );
                not_applied.push(failure(self.readable, source, &reason));
                continue;
            }
            applied.push(*input);
        }
        (applied, unit.flatten(), not_applied)
    }
}

fn same(one: &TimedSource<'_>, other: &TimedSource<'_>) -> bool {
    one.source.source == other.source.source
}

fn unit_name(unit: Option<Unit>) -> &'static str {
    unit.map_or("no unit", Unit::symbol)
}

/// Sources with why they failed.
type Failures = Vec<(SourceId, String)>;

/// The failures of `reports`: those of reading, and those of a metric that
/// does not apply, which read nothing.
fn split_failures(reports: &[MetricSourceReport]) -> (Failures, Failures) {
    let mut reading = Vec::new();
    let mut metric = Vec::new();
    for report in reports {
        match &report.result {
            Ok(_) => {}
            Err(error @ MetricSourceError::Metric(_)) => {
                metric.push((report.source, error.to_string()));
            }
            Err(error) => reading.push((report.source, error.to_string())),
        }
    }
    (reading, metric)
}

/// The counts of every source read to its end.
fn total_counts(reports: &[MetricSourceReport]) -> MetricCounts {
    let mut total = MetricCounts::default();
    for report in reports {
        if let Ok(MetricSourceOutcome::Extracted(counts)) = report.result {
            for (sum, add) in [
                (&mut total.records, counts.records),
                (&mut total.samples, counts.samples),
                (&mut total.missing_values, counts.missing_values),
                (&mut total.invalid_values, counts.invalid_values),
                (&mut total.missing_timestamps, counts.missing_timestamps),
                (&mut total.invalid_timestamps, counts.invalid_timestamps),
                (&mut total.unplaced_timestamps, counts.unplaced_timestamps),
                (&mut total.truncated, counts.truncated),
            ] {
                *sum = sum.saturating_add(add);
            }
        }
    }
    total
}
