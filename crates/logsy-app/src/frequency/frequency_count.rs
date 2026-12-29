//! The task that counts the events of the chosen sources for the Events
//! chart: which sources, the query, the buckets and the counts, and the top
//! occurrences of a field if one is given.

use std::collections::BTreeSet;
use std::sync::Arc;

use logsy_analytics::{
    AggregationLimits, EventFrequency, FrozenSources, TimeBuckets, TimedSource, count_events,
};
use logsy_model::{CancellationToken, SourceId};
use logsy_parser::{ProfileLimits, Query, SearchConfig, TimeRange, UntimedCounts};
use logsy_search::RegexLimits;

use super::top_occurrences::{TopOccurrences, count_top};
use crate::chart::{Span, choose_buckets};
use crate::source_reading::{
    Passes, Readable, SourceToRead, failure, frequency_failures, frozen_extent, is_cancelled,
    read_of, read_sources, take_failures, timed,
};
use crate::text_query::text_query;
use crate::{FailedSource, LeftOutSource, Progress, SearchInput, SourceRead};

/// The name of the search profile that a query is compiled into.
const QUERY: &str = "events";

/// Everything a count needs, so that it can run on a worker.
pub(crate) struct CountRequest {
    /// In the order of the session.
    pub(crate) sources: Vec<SourceToRead>,
    /// The sources to count; `None` for all.
    pub(crate) chosen: Option<BTreeSet<SourceId>>,
    /// The query, if one with text was entered.
    pub(crate) query: Option<SearchInput>,
    /// The range; `None` for the whole time of the events.
    pub(crate) range: Option<TimeRange>,
    pub(crate) search: SearchConfig,
    pub(crate) profiles: ProfileLimits,
    pub(crate) regex: RegexLimits,
    pub(crate) buckets: AggregationLimits,
    /// The most buckets to pick a width for.
    pub(crate) most_buckets: u32,
    /// The field whose top occurrences are counted too, if one is given.
    pub(crate) top_field: Option<String>,
}

/// A count with what it was made from. It holds the frozen sources, which
/// keep a handle per source open, so that the records behind any number
/// can be found again; drop it on a worker. A task that finds
/// records holds them too, until it ends.
#[derive(Debug)]
pub(crate) struct Counted {
    /// `None` if no event had a usable time, so there are no buckets.
    pub(crate) frequency: Option<EventFrequency>,
    pub(crate) buckets: Option<TimeBuckets>,
    /// The events of the counted sources that have no place on the
    /// timeline, also when none has one.
    pub(crate) untimed: UntimedCounts,
    /// The text of the query counted, if there is one.
    pub(crate) query: Option<String>,
    /// The top occurrences, if a field was given; why there are none in
    /// words.
    pub(crate) top: Option<Result<TopOccurrences, String>>,
    pub(crate) left_out: Vec<LeftOutSource>,
    pub(crate) failed: Vec<FailedSource>,
    /// The counted sources, as they were frozen.
    pub(crate) read: Vec<SourceRead>,
    /// Every source that was frozen, also one that failed later.
    pub(crate) frozen: Arc<FrozenSources>,
}

/// What the task answers with: `None` if it was cancelled.
pub(crate) type CountAnswer = Result<Option<Counted>, String>;

/// Compiles the query and the profiles, freezes the chosen sources that can
/// be read, finds the time of their events if no range is given, and counts
/// them per bucket.
///
/// A source that fails is left out, and the others are read again: its
/// events neither widen the buckets nor are counted in part. That is at
/// most once per source in each pass. `progress` is told the bytes read
/// over all passes.
///
/// # Errors
///
/// Returns why nothing can be counted: the query or the range cannot be
/// used.
pub(crate) fn run(
    request: CountRequest,
    cancel: &CancellationToken,
    mut progress: impl FnMut(Progress),
) -> CountAnswer {
    let entered = request.query.filter(|query| !query.text.is_empty());
    let top_field = request.top_field.map(|field| field.trim().to_owned());
    let top_field = top_field.filter(|field| !field.is_empty());
    let query = match &entered {
        Some(input) => {
            let profile = text_query(QUERY, input, &request.regex);
            let profile = profile.map_err(|why| format!("the query cannot be used: {why}"))?;
            Some(profile.query().clone())
        }
        None => None,
    };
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
    let counts = count_frozen(
        frozen.inputs(&live),
        &readable,
        Counting {
            range: request.range,
            query,
            search: &request.search,
            buckets: &request.buckets,
            most_buckets: request.most_buckets,
            top_field: top_field.as_deref(),
        },
        &mut failed,
        cancel,
        &mut progress,
    )?;
    let Some((counts, untimed, read, top)) = counts else {
        return Ok(None);
    };
    let (frequency, buckets) = counts.unzip();
    Ok(Some(Counted {
        frequency,
        buckets,
        untimed,
        query: entered.map(|input| input.text),
        top,
        left_out,
        failed,
        read,
        frozen: Arc::new(frozen),
    }))
}

/// The counts with their buckets, `None` if no event had a usable time, the
/// events without a place on the timeline, the sources in them, and the top
/// occurrences if a field was given.
type FrozenCount = (
    Option<(EventFrequency, TimeBuckets)>,
    UntimedCounts,
    Vec<SourceRead>,
    Option<Result<TopOccurrences, String>>,
);

/// What to count, besides the sources.
struct Counting<'r> {
    range: Option<TimeRange>,
    query: Option<Query>,
    search: &'r SearchConfig,
    buckets: &'r AggregationLimits,
    most_buckets: u32,
    top_field: Option<&'r str>,
}

/// The counts of `inputs`, the frozen sources, and the sources that are in
/// them; `None` inside if no event had a usable time, and outside if it was
/// cancelled. Sources that fail are moved to `failed`.
fn count_frozen(
    mut inputs: Vec<TimedSource<'_>>,
    readable: &[Readable],
    counting: Counting<'_>,
    failed: &mut Vec<FailedSource>,
    cancel: &CancellationToken,
    progress: &mut impl FnMut(Progress),
) -> Result<Option<FrozenCount>, String> {
    let planned = if counting.range.is_some() { 1 } else { 2 };
    let planned = planned + u64::from(counting.top_field.is_some());
    let top = (counting.top_field, counting.search);
    let mut passes = Passes::new(&inputs, planned, progress);
    let span = match counting.range {
        Some(range) => Span::Range(range),
        None => {
            let extent = frozen_extent(
                &mut inputs,
                readable,
                counting.search,
                failed,
                cancel,
                &mut passes,
            );
            match extent {
                None => return Ok(None),
                Some((Some(extent), _)) => Span::Events(extent),
                Some((None, untimed)) => {
                    let Some(top) = top_of(top, &inputs, readable, cancel, &mut passes) else {
                        return Ok(None);
                    };
                    return Ok(Some((None, untimed, read_of(&inputs, readable), top)));
                }
            }
        }
    };
    let buckets = choose_buckets(span, counting.buckets, u128::from(counting.most_buckets))?;
    let queries: Vec<Query> = counting.query.into_iter().collect();
    // Each round leaves out at least one source, or is the last.
    loop {
        let (frequency, reports) = count_events(
            &inputs,
            buckets,
            &queries,
            counting.search,
            cancel,
            passes.reporter(),
        );
        passes.end_pass(&inputs);
        if is_cancelled(&reports) {
            return Ok(None);
        }
        if !take_failures(&mut inputs, frequency_failures(&reports), readable, failed) {
            let Some(top) = top_of(top, &inputs, readable, cancel, &mut passes) else {
                return Ok(None);
            };
            let read = read_of(&inputs, readable);
            let untimed = frequency.untimed();
            return Ok(Some((Some((frequency, buckets)), untimed, read, top)));
        }
        passes.again(&inputs);
    }
}

/// The top occurrences of `field`, if one is given, in `inputs`: `None` if
/// it was cancelled, and `None` inside without a field.
fn top_of<P: FnMut(Progress)>(
    (field, search): (Option<&str>, &SearchConfig),
    inputs: &[TimedSource<'_>],
    readable: &[Readable],
    cancel: &CancellationToken,
    passes: &mut Passes<'_, P>,
) -> Option<Option<Result<TopOccurrences, String>>> {
    let Some(field) = field else {
        return Some(None);
    };
    count_top(inputs, readable, (field, search), cancel, passes).map(Some)
}
