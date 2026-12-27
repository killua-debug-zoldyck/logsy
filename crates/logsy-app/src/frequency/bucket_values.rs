//! The numbers of one bucket of the Events chart, or the sums over a
//! stretch of them, as the screen writes them.

use std::ops::Range;

use logsy_analytics::EventFrequency;
use logsy_parser::{Severity, UtcTimestamp};

/// The events of one or more neighbouring buckets.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BucketValues {
    /// The first instant, in.
    pub start: UtcTimestamp,
    /// The instant after the last, out.
    pub end: UtcTimestamp,
    /// Every event.
    pub total: u64,
    /// Events of each level, in the order of [`Severity::ALL`].
    levels: [u64; 6],
    /// Events without a recognized level.
    pub no_level: u64,
    /// Events that match the query, if there is one.
    pub query: Option<u64>,
}

impl BucketValues {
    /// The sums over `buckets` of `frequency`, with the first query's matches
    /// if `has_query`; `None` for an empty range or one beyond the buckets.
    pub(crate) fn of(
        frequency: &EventFrequency,
        buckets: Range<usize>,
        has_query: bool,
    ) -> Option<Self> {
        let all = frequency.buckets().get(buckets)?;
        let (first, last) = (all.first()?, all.last()?);
        let mut values = Self {
            start: first.start(),
            end: last.end(),
            total: 0,
            levels: [0; 6],
            no_level: 0,
            query: has_query.then_some(0),
        };
        for bucket in all {
            values.total = values.total.saturating_add(bucket.total());
            for (sum, level) in values.levels.iter_mut().zip(Severity::ALL) {
                *sum = sum.saturating_add(bucket.severities().count(level));
            }
            values.no_level = values
                .no_level
                .saturating_add(bucket.severities().unknown());
            let matched = bucket.query_counts().first().copied().unwrap_or(0);
            values.query = values.query.map(|sum| sum.saturating_add(matched));
        }
        Some(values)
    }

    /// Events of `level`.
    pub fn level(&self, level: Severity) -> u64 {
        let slot = Severity::ALL.iter().position(|one| *one == level);
        slot.and_then(|slot| self.levels.get(slot))
            .copied()
            .unwrap_or(0)
    }
}
