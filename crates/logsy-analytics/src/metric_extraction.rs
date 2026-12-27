use std::ops::ControlFlow;

use logsy_model::CancellationToken;
use logsy_parser::{
    CapturePattern, EventClock, EventText, FieldExtraction, FieldRule, FieldType, FieldValue,
    GroupingOutcome, SearchConfig, Untimed, read_events,
};

use crate::{
    MetricCounts, MetricDefinition, MetricSample, MetricSource, MetricSourceError,
    MetricSourceOutcome, MetricSourceReport, MetricValue, TimedSource,
};

/// Extracts `metric` from every source and hands each timestamped
/// value to `visit`, in source order, then file order.
///
/// Each source's records are grouped by its own profile. A record becomes a
/// [`MetricSample`] when it has a value (the metric's capture, or its
/// profile field, on the first line that matches) and a timestamp (the
/// profile's rule on the record's first line, placed on the UTC timeline
/// with the input's zone or else the profile's). Everything else is
/// counted in [`MetricCounts`], never turned into a zero.
///
/// Every source is reported once, in order. A source the metric does not
/// apply to, or that fails to read, is reported as such and does not stop
/// the others. Records are read up to the reader's read limit (longer ones
/// are counted as truncated), lines with `config`'s limits; `cancel` is
/// checked before every read.
pub fn extract_metric(
    inputs: &[TimedSource<'_>],
    metric: &MetricDefinition,
    config: &SearchConfig,
    cancel: &CancellationToken,
    mut visit: impl FnMut(MetricSample) -> ControlFlow<()>,
) -> Vec<MetricSourceReport> {
    let mut stopped = false;
    inputs
        .iter()
        .map(|input| {
            let result = if stopped {
                Ok(MetricSourceOutcome::Stopped)
            } else {
                extract_one(input, metric, config, cancel, &mut visit)
            };
            stopped |= matches!(result, Ok(MetricSourceOutcome::Stopped));
            MetricSourceReport {
                source: input.source.source,
                result,
            }
        })
        .collect()
}

/// How one source's profile yields the metric's value.
enum ValueRule<'p> {
    Capture(&'p CapturePattern, FieldType),
    Field(&'p FieldRule),
}

impl ValueRule<'_> {
    fn extract(&self, text: &str) -> FieldExtraction {
        match self {
            Self::Capture(pattern, value_type) => pattern.extract(text, *value_type),
            Self::Field(rule) => rule.extract(text),
        }
    }
}

fn extract_one(
    input: &TimedSource<'_>,
    metric: &MetricDefinition,
    config: &SearchConfig,
    cancel: &CancellationToken,
    visit: &mut impl FnMut(MetricSample) -> ControlFlow<()>,
) -> Result<MetricSourceOutcome, MetricSourceError> {
    let profile = input.source.profile;
    let resolved = metric.resolve(profile).map_err(MetricSourceError::Metric)?;
    let rule = match metric.source() {
        MetricSource::Capture(pattern) => ValueRule::Capture(pattern, resolved.value_type()),
        MetricSource::Field(name) => ValueRule::Field(profile.field(name).ok_or_else(|| {
            MetricSourceError::Metric(crate::MetricError::UnknownField { name: name.clone() })
        })?),
    };
    let mut clock = EventClock::new(input);
    let mut counts = MetricCounts::default();
    let mut failure = None;

    let outcome = read_events(&input.source, config, cancel, |event| {
        counts.records += 1;
        counts.truncated += u64::from(event.is_truncated());
        let Some((value, value_range)) = value_of(&rule, event, &mut counts) else {
            return ControlFlow::Continue(());
        };
        let timestamp = match clock.place(event) {
            Ok(timestamp) => timestamp,
            Err(untimed) => {
                *match untimed {
                    Untimed::Missing => &mut counts.missing_timestamps,
                    Untimed::Invalid => &mut counts.invalid_timestamps,
                    Untimed::Unplaced => &mut counts.unplaced_timestamps,
                } += 1;
                return ControlFlow::Continue(());
            }
        };
        let Some(value_span) = event.source_span(value_range) else {
            failure = Some(MetricSourceError::UnmappedValue {
                event_start: event.event().span().start(),
            });
            return ControlFlow::Break(());
        };
        counts.samples += 1;
        visit(MetricSample {
            event: event.event(),
            timestamp,
            value,
            value_span,
        })
    })
    .map_err(MetricSourceError::Read)?;
    if let Some(error) = failure {
        return Err(error);
    }
    Ok(match outcome {
        GroupingOutcome::Completed { .. } => MetricSourceOutcome::Extracted(counts),
        GroupingOutcome::Cancelled => MetricSourceOutcome::Cancelled,
        GroupingOutcome::Stopped => MetricSourceOutcome::Stopped,
    })
}

/// The record's value and its range in the text, or `None` after counting
/// why there is none.
fn value_of(
    rule: &ValueRule<'_>,
    event: &EventText<'_>,
    counts: &mut MetricCounts,
) -> Option<(MetricValue, std::ops::Range<usize>)> {
    match rule.extract(event.text()) {
        FieldExtraction::Value {
            value: FieldValue::Integer(value),
            span,
        } => Some((MetricValue::Integer(value), span)),
        FieldExtraction::Value {
            value: FieldValue::Float(value),
            span,
        } => Some((MetricValue::Float(value), span)),
        // `resolve` admits numeric types only, so a text value cannot
        // occur; it would not be a number, so it counts as invalid.
        FieldExtraction::Value {
            value: FieldValue::Text(_),
            ..
        }
        | FieldExtraction::Invalid { .. } => {
            counts.invalid_values += 1;
            None
        }
        FieldExtraction::Missing => {
            counts.missing_values += 1;
            None
        }
    }
}
