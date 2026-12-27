use std::fmt;
use std::ops::ControlFlow;

use logsy_model::{CancellationToken, EventRef, SourceId};
use logsy_parser::{
    EventClock, EventText, FieldExtraction, FrozenSources, GroupingOutcome, Query, SearchConfig,
    Severity, SourceChange, TimeRange, grouped_digits, read_events,
};

use crate::{
    BinPlacement, DrillDownCap, DrillDownError, MetricDefinition, MetricSample,
    MetricSourceOutcome, TimedSource, ValueBins, extract_metric,
};

/// The part of a chart whose records are wanted. It names what the chart
/// counted, in the chart's own terms.
#[derive(Clone, Copy, Debug)]
pub enum ChartPart<'a> {
    /// Samples of a metric: a point or bucket of a line chart, a bin of a
    /// histogram, or a cell of a heatmap.
    Samples {
        /// The chart's metric.
        metric: &'a MetricDefinition,
        /// The buckets' time, from
        /// [`TimeBuckets::time_range`](crate::TimeBuckets::time_range);
        /// `None` for a chart without a time axis.
        time: Option<TimeRange>,
        /// The chart's value bins and the place in them; `None` for a chart
        /// without them.
        values: Option<(ValueBins, BinPlacement)>,
    },
    /// Events of a frequency chart.
    Events {
        /// The buckets' time.
        time: TimeRange,
        /// Only this level; `Some(None)` is the count of events without a
        /// known level.
        severity: Option<Option<Severity>>,
        /// Only events that match this query of the chart.
        query: Option<&'a Query>,
    },
    /// Events with one of a field's top values.
    TopValue {
        /// The field.
        field: &'a str,
        /// The value, as the chart writes it.
        value: &'a str,
    },
}

/// How [`drill_down`] ended.
#[derive(Debug)]
pub enum DrillDownOutcome {
    /// Exactly the records that the chart counts.
    Found(Contributors),
    /// These sources changed since the chart was made, so their records
    /// cannot be told any more. Make the chart again.
    SourcesChanged(Vec<(SourceId, SourceChange)>),
    /// Another number of records was found than the chart counts: the chart
    /// was made from other sources, profiles or settings than were given.
    /// None are returned, because they would not be the chart's.
    CountDiffers {
        /// The chart's number.
        expected: u64,
        /// The number found.
        found: u64,
    },
    /// The token was cancelled.
    Cancelled,
}

/// The records behind part of a chart.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Contributors {
    /// The records, by source, then in file order; the first ones if there
    /// are more than the cap.
    pub records: Vec<EventRef>,
    /// How many there are in all. It equals the chart's number.
    pub total: u64,
}

impl Contributors {
    /// The notice to show if the list is cut at the cap.
    pub fn notice(&self) -> Option<ContributorsNotice> {
        let shown = self.records.len() as u64;
        (self.total > shown).then_some(ContributorsNotice {
            shown,
            total: self.total,
        })
    }
}

/// The data of the notice a view shows while a list of records is cut.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ContributorsNotice {
    /// Records in the list.
    pub shown: u64,
    /// Records behind the part of the chart.
    pub total: u64,
}

impl fmt::Display for ContributorsNotice {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "showing the first {} of {} records — select a smaller part of the chart",
            grouped_digits(self.shown),
            grouped_digits(self.total)
        )
    }
}

/// Finds the records that `part` of a chart counts, by reading its sources
/// again.
///
/// `frozen` are the sources the chart was made from, `inputs` the ones that
/// are open now, with the profiles and zones of the chart, and `expected` the
/// chart's own number for the part. Values and times are placed by the code
/// that made the chart, so edges are decided alike.
///
/// Nothing is returned unless it is right: sources that changed since the
/// chart was made are reported, before and after reading, and so is a number
/// that differs from `expected`. A source that only grew is read as it was.
///
/// At most `cap` records are kept, 48 bytes each; all are counted. Run it as
/// a task: it reads every source to its end, and `cancel` is checked before
/// every read.
///
/// # Errors
///
/// Returns a [`DrillDownError`] if a source cannot be read.
pub fn drill_down(
    frozen: &FrozenSources,
    inputs: &[TimedSource<'_>],
    part: &ChartPart<'_>,
    expected: u64,
    cap: DrillDownCap,
    config: &SearchConfig,
    cancel: &CancellationToken,
) -> Result<DrillDownOutcome, DrillDownError> {
    let changed = frozen.changes(inputs);
    if !changed.is_empty() {
        return Ok(DrillDownOutcome::SourcesChanged(changed));
    }
    let mut found = Contributors::default();
    let sources = frozen.inputs(inputs);
    let finished = collect(&sources, part, config, cancel, |event| {
        found.total += 1;
        if found.records.len() < cap.get() {
            found.records.push(event);
        }
    })?;
    if !finished {
        return Ok(DrillDownOutcome::Cancelled);
    }
    let changed = frozen.changes(inputs);
    if !changed.is_empty() {
        return Ok(DrillDownOutcome::SourcesChanged(changed));
    }
    if found.total != expected {
        return Ok(DrillDownOutcome::CountDiffers {
            expected,
            found: found.total,
        });
    }
    Ok(DrillDownOutcome::Found(found))
}

/// The record that `sample` was read from, such as a point of a downsampled
/// series, whatever its place in the drawing.
///
/// # Errors
///
/// Returns [`DrillDownError::SourceChanged`] if its source is not what it was
/// when the chart was made.
pub fn sample_record(
    frozen: &FrozenSources,
    inputs: &[TimedSource<'_>],
    sample: &MetricSample,
) -> Result<EventRef, DrillDownError> {
    let provenance = sample.event.provenance();
    let source = provenance.source();
    let changed = frozen.changes(inputs);
    let change = changed.iter().find(|(changed, _)| *changed == source);
    if let Some((source, change)) = change {
        return Err(DrillDownError::SourceChanged {
            source: *source,
            change: *change,
        });
    }
    Ok(sample.event)
}

/// Passes every record of `part` to `visit`; `false` if cancelled.
fn collect(
    sources: &[TimedSource<'_>],
    part: &ChartPart<'_>,
    config: &SearchConfig,
    cancel: &CancellationToken,
    mut visit: impl FnMut(EventRef),
) -> Result<bool, DrillDownError> {
    match *part {
        ChartPart::Samples {
            metric,
            time,
            values,
        } => collect_samples(sources, metric, config, cancel, |sample| {
            let in_time = time.is_none_or(|time| time.contains(sample.timestamp.instant()));
            let in_bin = values.is_none_or(|(bins, place)| bins.place(sample.value) == place);
            if in_time && in_bin {
                visit(sample.event);
            }
        }),
        ChartPart::Events {
            time,
            severity,
            query,
        } => collect_events(sources, config, cancel, visit, |input| {
            let mut clock = EventClock::new(input);
            let profile = input.source.profile;
            Box::new(move |event| {
                let placed = clock.place(event);
                placed.is_ok_and(|placed| time.contains(placed.instant()))
                    && severity.is_none_or(|level| profile.severity_of(event.first_line()) == level)
                    && query.is_none_or(|query| event.matches(query))
            })
        }),
        ChartPart::TopValue { field, value } => {
            collect_events(sources, config, cancel, visit, |input| {
                let rule = input.source.profile.field(field);
                Box::new(move |event| {
                    rule.is_some_and(|rule| match rule.extract(event.text()) {
                        FieldExtraction::Value { value: found, .. } => found.to_string() == value,
                        FieldExtraction::Missing | FieldExtraction::Invalid { .. } => false,
                    })
                })
            })
        }
    }
}

fn collect_samples(
    sources: &[TimedSource<'_>],
    metric: &MetricDefinition,
    config: &SearchConfig,
    cancel: &CancellationToken,
    mut visit: impl FnMut(MetricSample),
) -> Result<bool, DrillDownError> {
    let reports = extract_metric(sources, metric, config, cancel, |sample| {
        visit(sample);
        ControlFlow::Continue(())
    });
    for report in reports {
        match report.result {
            Ok(MetricSourceOutcome::Extracted(_) | MetricSourceOutcome::Stopped) => {}
            Ok(MetricSourceOutcome::Cancelled) => return Ok(false),
            // The metric does not apply to this source, so the chart has
            // nothing from it either.
            Err(crate::MetricSourceError::Metric(_)) => {}
            Err(error) => {
                return Err(DrillDownError::Metric {
                    source: report.source,
                    error,
                });
            }
        }
    }
    Ok(true)
}

/// Whether an event of one source is counted.
type Counted<'a> = Box<dyn FnMut(&EventText<'_>) -> bool + 'a>;

fn collect_events<'a>(
    sources: &[TimedSource<'a>],
    config: &SearchConfig,
    cancel: &CancellationToken,
    mut visit: impl FnMut(EventRef),
    counted_in: impl Fn(&TimedSource<'a>) -> Counted<'a>,
) -> Result<bool, DrillDownError> {
    for input in sources {
        let mut counted = counted_in(input);
        let outcome = read_events(&input.source, config, cancel, |event| {
            if counted(event) {
                visit(event.event());
            }
            ControlFlow::Continue(())
        });
        match outcome {
            Ok(GroupingOutcome::Cancelled) => return Ok(false),
            Ok(GroupingOutcome::Completed { .. } | GroupingOutcome::Stopped) => {}
            Err(error) => {
                return Err(DrillDownError::Read {
                    source: input.source.source,
                    error,
                });
            }
        }
    }
    Ok(true)
}
