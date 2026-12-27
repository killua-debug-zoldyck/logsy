use std::error::Error;
use std::fmt;
use std::ops::ControlFlow;

use logsy_io::{PositionedReader, ReadError, ResolvedEncoding};
use logsy_model::{ByteOffset, ByteSpan, CancellationToken, EventRef, FileGeneration, SourceId};
use logsy_search::{Query, SearchConfig};

use crate::{
    EventReadError, FieldExtraction, FieldValue, GroupingError, GroupingOutcome, ParserProfile,
    read_events,
};

/// One source to read, with the profile that reads its format: the input
/// of field search, of [`read_events`] and of metric extraction.
#[derive(Clone, Copy, Debug)]
pub struct FieldSource<'a> {
    /// The open source.
    pub reader: &'a PositionedReader,
    /// Its encoding.
    pub encoding: ResolvedEncoding,
    /// The profile for its format; it may name the field with its own
    /// pattern.
    pub profile: &'a ParserProfile,
    /// The source's identity.
    pub source: SourceId,
    /// The file generation being read.
    pub generation: FileGeneration,
}

/// An event whose field value matches the query.
#[derive(Clone, Debug, PartialEq)]
pub struct FieldHit {
    /// The event.
    pub event: EventRef,
    /// The typed value.
    pub value: FieldValue,
    /// The value's original bytes in the source.
    pub value_span: ByteSpan,
}

/// What one source's field search counted.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FieldSearchCounts {
    /// Events read.
    pub records: u64,
    /// Events whose value matched the query.
    pub matched: u64,
    /// Events without a value for the field.
    pub missing: u64,
    /// Events whose captured text is not a value of the field's type.
    pub invalid: u64,
    /// Events longer than the reader's read limit, whose field was looked
    /// for in their first bytes only.
    pub truncated: u64,
}

/// How one source's field search ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FieldSourceOutcome {
    /// Every event was read.
    Searched(FieldSearchCounts),
    /// The source's profile does not define the field.
    FieldNotDefined,
    /// The token was cancelled; hits reported so far stand.
    Cancelled,
    /// The caller asked to stop.
    Stopped,
}

/// One source's result, reported whether it succeeded or failed.
#[derive(Debug)]
pub struct FieldSourceReport {
    /// The source.
    pub source: SourceId,
    /// What happened.
    pub result: Result<FieldSourceOutcome, FieldSearchError>,
}

/// Searches the field named `field` across `sources`: in each
/// source, every event (grouped by its profile's record boundary) has the
/// field extracted with that source's own pattern, and events whose value
/// matches `query` (include and exclude patterns, as in search) are
/// reported to `visit` in source order, then file order.
///
/// Every source is reported once, in order. A source whose profile does
/// not define the field, or that fails to read, is reported as such and
/// does not stop the others. Events without the field are counted as
/// missing, and values not of the field's type as invalid; neither matches.
/// An event is read up to the reader's read limit, and longer ones are
/// counted as truncated. Lines are read with `config`'s chunk and line
/// limits; `cancel` is checked before every read.
pub fn search_field(
    sources: &[FieldSource<'_>],
    field: &str,
    query: &Query,
    config: &SearchConfig,
    cancel: &CancellationToken,
    mut visit: impl FnMut(FieldHit) -> ControlFlow<()>,
) -> Vec<FieldSourceReport> {
    let mut stopped = false;
    sources
        .iter()
        .map(|source| {
            let result = if stopped {
                Ok(FieldSourceOutcome::Stopped)
            } else {
                search_one(source, field, query, config, cancel, &mut visit)
            };
            stopped |= matches!(result, Ok(FieldSourceOutcome::Stopped));
            FieldSourceReport {
                source: source.source,
                result,
            }
        })
        .collect()
}

fn search_one(
    input: &FieldSource<'_>,
    field: &str,
    query: &Query,
    config: &SearchConfig,
    cancel: &CancellationToken,
    visit: &mut impl FnMut(FieldHit) -> ControlFlow<()>,
) -> Result<FieldSourceOutcome, FieldSearchError> {
    let Some(rule) = input.profile.field(field) else {
        return Ok(FieldSourceOutcome::FieldNotDefined);
    };
    let mut counts = FieldSearchCounts::default();
    let mut failure = None;
    let outcome = read_events(input, config, cancel, |event| {
        counts.records += 1;
        counts.truncated += u64::from(event.is_truncated());
        let (value, range) = match rule.extract(event.text()) {
            FieldExtraction::Missing => {
                counts.missing += 1;
                return ControlFlow::Continue(());
            }
            FieldExtraction::Invalid { .. } => {
                counts.invalid += 1;
                return ControlFlow::Continue(());
            }
            FieldExtraction::Value { value, span } => (value, span),
        };
        if !query.is_match(event.text().get(range.clone()).unwrap_or_default()) {
            return ControlFlow::Continue(());
        }
        let Some(value_span) = event.source_span(range) else {
            failure = Some(FieldSearchError::UnmappedValue {
                event_start: event.event().span().start(),
            });
            return ControlFlow::Break(());
        };
        counts.matched += 1;
        visit(FieldHit {
            event: event.event(),
            value,
            value_span,
        })
    })?;
    if let Some(error) = failure {
        return Err(error);
    }
    Ok(match outcome {
        GroupingOutcome::Completed { .. } => FieldSourceOutcome::Searched(counts),
        GroupingOutcome::Cancelled => FieldSourceOutcome::Cancelled,
        GroupingOutcome::Stopped => FieldSourceOutcome::Stopped,
    })
}

/// Why searching one source's field failed.
#[derive(Debug)]
#[non_exhaustive]
pub enum FieldSearchError {
    /// Reading or grouping the source's lines failed.
    Grouping(GroupingError),
    /// Reading an event's bytes failed.
    Read(ReadError),
    /// A value could not be mapped back to source bytes. This is a defect in
    /// Logsy, reported rather than hidden.
    UnmappedValue {
        /// Where the event starts.
        event_start: ByteOffset,
    },
}

impl fmt::Display for FieldSearchError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Grouping(error) => fmt::Display::fmt(error, formatter),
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

impl Error for FieldSearchError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Grouping(error) => Some(error),
            Self::Read(error) => Some(error),
            Self::UnmappedValue { .. } => None,
        }
    }
}

impl From<GroupingError> for FieldSearchError {
    fn from(error: GroupingError) -> Self {
        Self::Grouping(error)
    }
}

impl From<EventReadError> for FieldSearchError {
    fn from(error: EventReadError) -> Self {
        match error {
            EventReadError::Grouping(error) => Self::Grouping(error),
            EventReadError::Read(error) => Self::Read(error),
        }
    }
}
