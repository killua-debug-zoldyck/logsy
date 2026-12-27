//! The task that finds the records behind part of a chart by reading the
//! chart's frozen sources again, with the choices of profile and zone that
//! the chart was made with.

use std::sync::Arc;

use logsy_analytics::{
    ChartPart, DrillDownCap, DrillDownOutcome, FrozenSources, MetricDefinition, MetricSpec,
    drill_down,
};
use logsy_model::CancellationToken;
use logsy_parser::{ProfileLimits, SearchConfig, TimeRange};
use logsy_search::RegexLimits;

use crate::source_reading::{SourceToRead, read_sources, timed};

/// What part of which chart.
pub(crate) enum RecordPart {
    /// Every event of a stretch of the Events chart.
    Events(TimeRange),
    /// The values of one metric in a stretch of the Metrics chart.
    Samples(TimeRange, MetricSpec),
}

/// Everything finding needs, so that it can run on a worker.
pub(crate) struct RecordsRequest {
    /// The chart's frozen sources; it may hold more than the part counts.
    pub(crate) frozen: Arc<FrozenSources>,
    /// Exactly the sources the part counts, as they are open now, each with
    /// the choice of profile and zone of the chart.
    pub(crate) sources: Vec<SourceToRead>,
    pub(crate) part: RecordPart,
    /// The chart's number for the part.
    pub(crate) expected: u64,
    pub(crate) search: SearchConfig,
    pub(crate) profiles: ProfileLimits,
    pub(crate) regex: RegexLimits,
}

/// What the task answers with.
pub(crate) type RecordsFound = Result<DrillDownOutcome, String>;

/// Finds the records. A source of the part that is not open now, or whose
/// choice cannot be resolved again, is reported as closed by the engine.
///
/// # Errors
///
/// Returns why nothing could be looked for, in words.
pub(crate) fn run(request: RecordsRequest, cancel: &CancellationToken) -> RecordsFound {
    let metric;
    let part = match &request.part {
        RecordPart::Events(time) => ChartPart::Events {
            time: *time,
            severity: None,
            query: None,
        },
        RecordPart::Samples(time, spec) => {
            metric = MetricDefinition::new(spec, &request.regex)
                .map_err(|error| format!("the metric cannot be used: {error}"))?;
            ChartPart::Samples {
                metric: &metric,
                time: Some(*time),
                values: None,
            }
        }
    };
    let wanted: Vec<_> = request.sources.iter().map(|one| one.source).collect();
    let frozen = request.frozen.only(|source| wanted.contains(&source));
    let frozen = frozen.map_err(|error| error.to_string())?;
    let Some((readable, _)) = read_sources(request.sources, &request.profiles, cancel) else {
        return Ok(DrillDownOutcome::Cancelled);
    };
    let live: Vec<_> = readable.iter().map(timed).collect();
    let found = drill_down(
        &frozen,
        &live,
        &part,
        request.expected,
        DrillDownCap::default(),
        &request.search,
        cancel,
    );
    found.map_err(|error| error.to_string())
}
