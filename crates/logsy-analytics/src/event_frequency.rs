use logsy_model::{CancellationToken, SourceId};
use logsy_parser::{EventReadError, Query, SearchConfig, TimedSource, UntimedCounts, UtcTimestamp};

use crate::placed_events::read_placed_events;
use crate::{SeverityCounts, TimeBuckets};

/// One time bucket's event counts.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FrequencyBucket {
    start: UtcTimestamp,
    end: UtcTimestamp,
    total: u64,
    severities: SeverityCounts,
    queries: Vec<u64>,
}

impl FrequencyBucket {
    /// The bucket's first instant.
    pub fn start(&self) -> UtcTimestamp {
        self.start
    }

    /// The instant after the bucket (excluded).
    pub fn end(&self) -> UtcTimestamp {
        self.end
    }

    /// Events in the bucket.
    pub fn total(&self) -> u64 {
        self.total
    }

    /// Events in the bucket by severity; they add up to the total.
    pub fn severities(&self) -> &SeverityCounts {
        &self.severities
    }

    /// For each query, in the order given, the events in the bucket that
    /// match it.
    pub fn query_counts(&self) -> &[u64] {
        &self.queries
    }
}

/// Event counts of every bucket, in time order, empty ones included, and
/// the events that fell in none.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EventFrequency {
    buckets: Vec<FrequencyBucket>,
    outside_range: u64,
    untimed: UntimedCounts,
}

impl EventFrequency {
    /// The buckets, in time order.
    pub fn buckets(&self) -> &[FrequencyBucket] {
        &self.buckets
    }

    /// Events placed on the timeline outside the buckets' range.
    pub fn outside_range(&self) -> u64 {
        self.outside_range
    }

    /// Events that could not be placed on the timeline.
    pub fn untimed(&self) -> UntimedCounts {
        self.untimed
    }
}

/// How reading one source's events ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FrequencyOutcome {
    /// Every event was read; `events` of them, in or out of the buckets.
    Counted {
        /// Events read.
        events: u64,
    },
    /// The token was cancelled; events counted so far stand.
    Cancelled,
}

/// One source's result, reported whether it succeeded or failed, by
/// [`count_events`] and by [`event_extent`](crate::event_extent).
#[derive(Debug)]
pub struct FrequencySourceReport {
    /// The source.
    pub source: SourceId,
    /// What happened.
    pub result: Result<FrequencyOutcome, EventReadError>,
}

/// Counts the events of `inputs` per time bucket, by severity and by query
///: the engine-side data of event frequency charts.
///
/// Each source's events are grouped by its own profile and placed on the
/// timeline by the profile's timestamp rule on their first line, with the
/// input's zone or else the profile's. An event's severity is the
/// profile's severity rule on its first line. An event matches a query when
/// at least one of its lines is a search result for it (include and
/// exclude patterns apply per line, as in search), and counts once
/// however many lines match. Events outside the buckets or without a
/// placeable time are counted apart.
///
/// Every source is reported once; one that fails to read does not stop the
/// others. Lines are read with `config`'s limits and `cancel` is checked
/// before every read. `on_progress` is told the bytes of `inputs` read so
/// far, every 1,024 events and after each source. Memory is the buckets'
/// counts (one per bucket, severity and query), whatever the number of
/// events.
pub fn count_events(
    inputs: &[TimedSource<'_>],
    buckets: TimeBuckets,
    queries: &[Query],
    config: &SearchConfig,
    cancel: &CancellationToken,
    on_progress: impl FnMut(u64),
) -> (EventFrequency, Vec<FrequencySourceReport>) {
    let mut counts =
        vec![(0u64, SeverityCounts::default(), vec![0u64; queries.len()]); buckets.len()];
    let mut outside_range = 0u64;
    let mut untimed = UntimedCounts::default();
    let reports = read_placed_events(
        inputs,
        config,
        cancel,
        on_progress,
        |input, event, placed| {
            let instant = match placed {
                Ok(instant) => instant,
                Err(reason) => {
                    untimed.add(reason);
                    return;
                }
            };
            let Some((total, levels, matched)) = buckets
                .index_of(instant)
                .and_then(|index| counts.get_mut(index))
            else {
                outside_range = outside_range.saturating_add(1);
                return;
            };
            *total = total.saturating_add(1);
            levels.add(input.source.profile.severity_of(event.first_line()));
            for (query, count) in queries.iter().zip(matched.iter_mut()) {
                if event.matches(query) {
                    *count = count.saturating_add(1);
                }
            }
        },
    );
    let buckets = counts
        .into_iter()
        .enumerate()
        .filter_map(|(index, (total, severities, queries))| {
            let (start, end) = buckets.range(index)?;
            Some(FrequencyBucket {
                start,
                end,
                total,
                severities,
                queries,
            })
        })
        .collect();
    (
        EventFrequency {
            buckets,
            outside_range,
            untimed,
        },
        reports,
    )
}
