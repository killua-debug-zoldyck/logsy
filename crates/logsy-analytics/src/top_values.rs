use std::collections::HashMap;
use std::error::Error;
use std::fmt;
use std::ops::ControlFlow;

use logsy_model::{ByteOffset, ByteSpan, CancellationToken, EventRef, SourceId};
use logsy_parser::{
    EventReadError, FieldExtraction, FieldSource, GroupingOutcome, SearchConfig, read_events,
};

use crate::DistributionLimits;

/// One value among the top occurrences, with its exact count and its first
/// occurrence.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TopValue {
    /// The value as text: a text field's capture, or a number written as
    /// Rust writes it (`200`, `0.5`).
    pub value: String,
    /// Events with this value.
    pub count: u64,
    /// The first event with it (source order, then file order).
    pub first: EventRef,
    /// The value's original bytes in that event.
    pub first_value_span: ByteSpan,
}

/// The most frequent values of a field, with exact totals: the
/// shown counts, [`not_shown`](Self::not_shown),
/// [`untracked`](Self::untracked) and [`too_long`](Self::too_long) add up
/// to [`with_value`](Self::with_value).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TopValues {
    entries: Vec<TopValue>,
    with_value: u64,
    missing: u64,
    invalid: u64,
    distinct: usize,
    not_shown: u64,
    untracked: u64,
    too_long: u64,
    distinct_limit_reached: bool,
}

impl TopValues {
    /// The values, most frequent first; ties in order of first occurrence.
    pub fn entries(&self) -> &[TopValue] {
        &self.entries
    }

    /// Events with a valid value.
    pub fn with_value(&self) -> u64 {
        self.with_value
    }

    /// Events without the field.
    pub fn missing(&self) -> u64 {
        self.missing
    }

    /// Events whose captured text is not a value of the field's type.
    pub fn invalid(&self) -> u64 {
        self.invalid
    }

    /// Distinct values tracked.
    pub fn distinct(&self) -> usize {
        self.distinct
    }

    /// Events whose value is tracked but not among the entries shown.
    pub fn not_shown(&self) -> u64 {
        self.not_shown
    }

    /// Events whose value first appeared after the distinct-value limit was
    /// reached, so it was not tracked: counted, but not ranked.
    pub fn untracked(&self) -> u64 {
        self.untracked
    }

    /// Events whose value is longer than the value length limit: counted,
    /// but not kept.
    pub fn too_long(&self) -> u64 {
        self.too_long
    }

    /// Whether the distinct-value limit was reached, so values seen later
    /// were not tracked (the ranking is exact among tracked values only).
    pub fn distinct_limit_reached(&self) -> bool {
        self.distinct_limit_reached
    }
}

/// How one source's count ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TopValuesOutcome {
    /// Every event was read.
    Counted {
        /// Events read.
        events: u64,
    },
    /// The source's profile does not define the field.
    FieldNotDefined,
    /// The token was cancelled; values counted so far stand.
    Cancelled,
}

/// One source's result, reported whether it succeeded or failed.
#[derive(Debug)]
pub struct TopValuesSourceReport {
    /// The source.
    pub source: SourceId,
    /// What happened.
    pub result: Result<TopValuesOutcome, TopValuesError>,
}

/// Why counting one source's values failed.
#[derive(Debug)]
#[non_exhaustive]
pub enum TopValuesError {
    /// Reading the source's events failed.
    Read(EventReadError),
    /// A value could not be mapped back to source bytes. This is a defect in
    /// Logsy, reported rather than hidden.
    UnmappedValue {
        /// Where the event starts.
        event_start: ByteOffset,
    },
}

impl fmt::Display for TopValuesError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Read(error) => fmt::Display::fmt(error, formatter),
            Self::UnmappedValue { event_start } => write!(
                formatter,
                "a field value in the event at byte {} could not be mapped back to the source; \
                 please report this as a Logsy bug",
                event_start.get()
            ),
        }
    }
}

impl Error for TopValuesError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Read(error) => Some(error),
            Self::UnmappedValue { .. } => None,
        }
    }
}

struct Tally {
    count: u64,
    order: u64,
    first: EventRef,
    first_value_span: ByteSpan,
}

/// Counts the values of the field `field` in every source (each event
/// grouped and read by its source's profile) and returns the `count` most
/// frequent.
///
/// At most `limits.max_distinct_values()` distinct values are tracked;
/// values first seen after that are counted as untracked, and values
/// longer than `limits.max_value_len()` bytes as too long, so totals stay
/// exact and memory bounded. Every source is reported once; one whose
/// profile lacks the field, or that fails to read, does not stop the
/// others. Lines are read with `config`'s limits and `cancel` is checked
/// before every read.
pub fn top_values(
    inputs: &[FieldSource<'_>],
    field: &str,
    count: usize,
    limits: &DistributionLimits,
    config: &SearchConfig,
    cancel: &CancellationToken,
) -> (TopValues, Vec<TopValuesSourceReport>) {
    let mut tallies: HashMap<String, Tally> = HashMap::new();
    let mut totals = TopValues::default();
    let reports = inputs
        .iter()
        .map(|input| TopValuesSourceReport {
            source: input.source,
            result: count_source(
                input,
                field,
                limits,
                config,
                cancel,
                &mut tallies,
                &mut totals,
            ),
        })
        .collect();

    let mut ranked: Vec<(String, Tally)> = tallies.into_iter().collect();
    ranked.sort_by(|(_, a), (_, b)| b.count.cmp(&a.count).then(a.order.cmp(&b.order)));
    totals.distinct = ranked.len();
    totals.not_shown = ranked
        .iter()
        .skip(count)
        .fold(0, |sum, (_, tally)| sum.saturating_add(tally.count));
    totals.entries = ranked
        .into_iter()
        .take(count)
        .map(|(value, tally)| TopValue {
            value,
            count: tally.count,
            first: tally.first,
            first_value_span: tally.first_value_span,
        })
        .collect();
    (totals, reports)
}

fn count_source(
    input: &FieldSource<'_>,
    field: &str,
    limits: &DistributionLimits,
    config: &SearchConfig,
    cancel: &CancellationToken,
    tallies: &mut HashMap<String, Tally>,
    totals: &mut TopValues,
) -> Result<TopValuesOutcome, TopValuesError> {
    let Some(rule) = input.profile.field(field) else {
        return Ok(TopValuesOutcome::FieldNotDefined);
    };
    let mut events = 0u64;
    let mut failure = None;
    let outcome = read_events(input, config, cancel, |event| {
        events = events.saturating_add(1);
        let (value, range) = match rule.extract(event.text()) {
            FieldExtraction::Value { value, span } => (value.to_string(), span),
            FieldExtraction::Missing => {
                totals.missing = totals.missing.saturating_add(1);
                return ControlFlow::Continue(());
            }
            FieldExtraction::Invalid { .. } => {
                totals.invalid = totals.invalid.saturating_add(1);
                return ControlFlow::Continue(());
            }
        };
        totals.with_value = totals.with_value.saturating_add(1);
        if value.len() > limits.max_value_len() {
            totals.too_long = totals.too_long.saturating_add(1);
            return ControlFlow::Continue(());
        }
        if let Some(tally) = tallies.get_mut(&value) {
            tally.count = tally.count.saturating_add(1);
            return ControlFlow::Continue(());
        }
        if tallies.len() >= limits.max_distinct_values() {
            totals.distinct_limit_reached = true;
            totals.untracked = totals.untracked.saturating_add(1);
            return ControlFlow::Continue(());
        }
        let Some(first_value_span) = event.source_span(range) else {
            failure = Some(TopValuesError::UnmappedValue {
                event_start: event.event().span().start(),
            });
            return ControlFlow::Break(());
        };
        let order = tallies.len() as u64;
        tallies.insert(
            value,
            Tally {
                count: 1,
                order,
                first: event.event(),
                first_value_span,
            },
        );
        ControlFlow::Continue(())
    })
    .map_err(TopValuesError::Read)?;
    if let Some(error) = failure {
        return Err(error);
    }
    Ok(match outcome {
        GroupingOutcome::Cancelled => TopValuesOutcome::Cancelled,
        // Reading stops early only on a failure, handled above.
        GroupingOutcome::Completed { .. } | GroupingOutcome::Stopped => {
            TopValuesOutcome::Counted { events }
        }
    })
}
