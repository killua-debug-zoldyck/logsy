//! Which time buckets a chart over time uses: Logsy picks a round width
//! that gives a chart of a readable number of bars or points.

use std::time::Duration;

use logsy_analytics::{AggregationLimits, EventExtent, TimeBuckets};
use logsy_parser::{TimeRange, UtcTimestamp};

/// The most buckets that Logsy picks a width for in the Metrics chart: about
/// one point per 5 pixels of a wide chart. **Provisional**, until it is
/// measured against real screens.
pub(crate) const CHOSEN_BUCKETS: u128 = 240;
/// The most buckets of the Events chart: its stacked bars carry fill
/// patterns, which shimmer in bars much narrower than 12 pixels (P36), so
/// it has fewer, wider bars, about 12 pixels each in a window 1,440 wide.
pub(crate) const EVENTS_BUCKETS: u128 = 90;

/// The most buckets that Logsy picks a width for in the Events chart,
/// 90 unless a test of the counting asks for others.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EventsBuckets(pub u32);

impl Default for EventsBuckets {
    fn default() -> Self {
        Self(EVENTS_BUCKETS as u32)
    }
}

const MILLISECOND: u64 = 1;
const SECOND: u64 = 1_000;
const MINUTE: u64 = 60 * SECOND;
const HOUR: u64 = 60 * MINUTE;
const DAY: u64 = 24 * HOUR;

/// The round widths, in milliseconds, from the shortest the engine takes
/// to the longest (366 days).
const WIDTHS: [u64; 34] = [
    MILLISECOND,
    2 * MILLISECOND,
    5 * MILLISECOND,
    10 * MILLISECOND,
    20 * MILLISECOND,
    50 * MILLISECOND,
    100 * MILLISECOND,
    200 * MILLISECOND,
    500 * MILLISECOND,
    SECOND,
    2 * SECOND,
    5 * SECOND,
    10 * SECOND,
    15 * SECOND,
    30 * SECOND,
    MINUTE,
    2 * MINUTE,
    5 * MINUTE,
    10 * MINUTE,
    15 * MINUTE,
    30 * MINUTE,
    HOUR,
    2 * HOUR,
    3 * HOUR,
    6 * HOUR,
    12 * HOUR,
    DAY,
    2 * DAY,
    7 * DAY,
    14 * DAY,
    30 * DAY,
    91 * DAY,
    183 * DAY,
    366 * DAY,
];

const NANOS_PER_MILLISECOND: i128 = 1_000_000;
const NANOS_PER_SECOND: i128 = 1_000_000_000;

/// What the buckets must cover.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Span {
    /// Every event, from the first to the last: the buckets start and end
    /// at multiples of their width, counted from 1970, so their edges are
    /// round times.
    Events(EventExtent),
    /// The range the user asked for, exactly: its start is in, its end out.
    Range(TimeRange),
}

/// Buckets over `span` of the shortest round width that gives at most
/// `most`, such as [`CHOSEN_BUCKETS`]; if even 366 days gives more, of 366
/// days, up to what `limits` allow.
///
/// # Errors
///
/// Returns why no buckets fit, in words that say what to do.
pub(crate) fn choose_buckets(
    span: Span,
    limits: &AggregationLimits,
    most: u128,
) -> Result<TimeBuckets, String> {
    let (start, end, aligned) = match span {
        // The last event is in: up to the instant after it.
        Span::Events(extent) => (nanos(extent.first), nanos(extent.last) + 1, true),
        Span::Range(range) => (nanos(range.start()), nanos(range.end()), false),
    };
    let fitted = |width: u64| {
        let width = i128::from(width) * NANOS_PER_MILLISECOND;
        let (start, end) = if aligned {
            (
                start.div_euclid(width) * width,
                end.div_euclid(width) * width + width * i128::from(end.rem_euclid(width) != 0),
            )
        } else {
            (start, end)
        };
        let count = u128::try_from((end - start + width - 1) / width).unwrap_or(u128::MAX);
        (start, end, width, count)
    };
    let longest = WIDTHS[WIDTHS.len() - 1];
    let (start, end, width, _) = WIDTHS
        .into_iter()
        .map(fitted)
        .find(|(_, _, _, count)| *count <= most)
        .unwrap_or_else(|| fitted(longest));
    let too_long = || {
        format!(
            "the events span more than {} buckets of 366 days; count a shorter range",
            limits.max_buckets()
        )
    };
    let (Some(start), Some(end)) = (instant(start), instant(end)) else {
        return Err(too_long());
    };
    let width = Duration::from_nanos(u64::try_from(width).map_err(|_| too_long())?);
    TimeBuckets::new(start, end, width, limits).map_err(|error| match error {
        logsy_analytics::AggregationError::TooManyBuckets { .. } => too_long(),
        other => other.to_string(),
    })
}

/// Nanoseconds since 1970: every instant fits in an i128.
fn nanos(at: UtcTimestamp) -> i128 {
    i128::from(at.unix_seconds()) * NANOS_PER_SECOND + i128::from(at.subsec_nanos())
}

fn instant(nanos: i128) -> Option<UtcTimestamp> {
    let seconds = i64::try_from(nanos.div_euclid(NANOS_PER_SECOND)).ok()?;
    UtcTimestamp::from_unix(
        seconds,
        u32::try_from(nanos.rem_euclid(NANOS_PER_SECOND)).ok()?,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 2026-03-01 09:15:00 UTC plus `seconds` and `nanos`.
    fn at(seconds: i64, nanos: u32) -> UtcTimestamp {
        UtcTimestamp::from_unix(1_772_356_500 + seconds, nanos).unwrap_or_else(|| panic!("instant"))
    }

    fn events(first: UtcTimestamp, last: UtcTimestamp) -> Span {
        Span::Events(EventExtent { first, last })
    }

    fn chosen(span: Span) -> TimeBuckets {
        choose_buckets(span, &AggregationLimits::default(), CHOSEN_BUCKETS)
            .unwrap_or_else(|why| panic!("{why}"))
    }

    fn year(year: i64) -> UtcTimestamp {
        // 1 January of `year`, close enough with 365.2425 days a year.
        let seconds = (year - 1970) * 31_556_952;
        UtcTimestamp::from_unix(seconds, 0).unwrap_or_else(|| panic!("year"))
    }

    #[test]
    fn one_event_gives_one_bucket() {
        let buckets = chosen(events(at(5, 1), at(5, 1)));
        assert_eq!(buckets.len(), 1);
        // A millisecond, from a round one.
        assert_eq!(buckets.range(0), Some((at(5, 0), at(5, 1_000_000))));
    }

    #[test]
    fn the_shortest_round_width_with_at_most_240_buckets_is_taken() {
        // 09:15:00 to 09:59:59: 45 minutes are 270 buckets of 10 s, 180 of 15 s.
        let buckets = chosen(events(at(0, 0), at(2_699, 0)));
        assert_eq!(buckets.len(), 180);
        assert_eq!(buckets.range(0), Some((at(0, 0), at(15, 0))));
        // Starts and ends at round times, so the last event is in.
        let buckets = chosen(events(at(7, 0), at(52, 0)));
        assert_eq!(buckets.range(0).map(|range| range.0), Some(at(7, 0)));
        let last = buckets.range(buckets.len() - 1);
        assert_eq!(last.map(|range| range.1), Some(at(52, 200_000_000)));
    }

    #[test]
    fn the_events_chart_takes_fewer_wider_buckets() {
        // 35 minutes: 210 buckets of 10 s, 140 of 15 s, 70 of 30 s.
        let span = events(at(0, 0), at(2_099, 0));
        let limits = AggregationLimits::default();
        let buckets =
            choose_buckets(span, &limits, EVENTS_BUCKETS).unwrap_or_else(|why| panic!("{why}"));
        assert_eq!(buckets.len(), 70);
        assert_eq!(buckets.range(0), Some((at(0, 0), at(30, 0))));
        assert_eq!(chosen(span).len(), 210);
    }

    #[test]
    fn a_range_keeps_its_start_and_end() {
        let range = TimeRange::new(at(3, 0), at(63, 0)).unwrap_or_else(|why| panic!("{why}"));
        let buckets = chosen(Span::Range(range));
        // 60 s: 300 buckets of 200 ms, 120 of 500 ms.
        assert_eq!(buckets.len(), 120);
        assert_eq!(buckets.range(0), Some((at(3, 0), at(3, 500_000_000))));
        assert_eq!(buckets.time_range(0..120), Some(range));
    }

    #[test]
    fn a_range_of_years_stays_within_the_bucket_limit() {
        let buckets = chosen(events(year(1500), year(2026)));
        // 526 years: more than 240 of 366 days, so 366 days.
        assert!((500..=530).contains(&buckets.len()), "{}", buckets.len());
        let buckets = chosen(events(year(2000), year(2026)));
        assert!(buckets.len() <= 240);
    }

    #[test]
    fn a_range_too_wide_is_an_error_not_a_panic() {
        let limits = AggregationLimits::default();
        let refused = choose_buckets(events(year(0), year(9999)), &limits, CHOSEN_BUCKETS);
        assert!(refused.is_err_and(|why| why.contains("shorter range")));
        let first = UtcTimestamp::from_unix(i64::MIN, 0).unwrap_or_else(|| panic!("min"));
        let last = UtcTimestamp::from_unix(i64::MAX, 999_999_999).unwrap_or_else(|| panic!("max"));
        let refused = choose_buckets(events(first, last), &limits, CHOSEN_BUCKETS);
        assert!(refused.is_err_and(|why| why.contains("shorter range")));
    }
}
