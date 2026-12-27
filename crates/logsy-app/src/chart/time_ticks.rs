//! Where the ticks of a time axis go and what they say: round times in UTC,
//! with the date where the day changes.

use logsy_parser::UtcTimestamp;

/// One tick of a time axis.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TimeTick {
    /// Its time.
    pub at: UtcTimestamp,
    /// Its label, in UTC.
    pub label: String,
}

const MILLISECOND: i128 = 1_000_000;
const SECOND: i128 = 1_000 * MILLISECOND;
const MINUTE: i128 = 60 * SECOND;
const HOUR: i128 = 60 * MINUTE;
const DAY: i128 = 24 * HOUR;
/// Long steps are multiples of 365 days: as round as calendar years and
/// as easy to place.
const YEAR: i128 = 365 * DAY;

/// The round steps below a year, from the shortest.
const STEPS: [i128; 30] = [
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
];

/// At most `most` ticks from `start` to `end`, both in, at the multiples
/// (counted from 1970) of the shortest round step that gives no more: from
/// a millisecond to about 10^11 years, so any range of instants has one.
/// The first tick and every one on another day than the one before it show
/// the date. When no multiple of a millisecond lies in the range, the start
/// alone. None if `most` is 0 or the range goes backwards.
pub fn time_ticks(start: UtcTimestamp, end: UtcTimestamp, most: usize) -> Vec<TimeTick> {
    let (from, to) = (nanos(start), nanos(end));
    if most == 0 || to < from {
        return Vec::new();
    }
    let most = i128::try_from(most).unwrap_or(i128::MAX);
    let years = (0..12).flat_map(|power| [1, 2, 5].map(|times| times * 10_i128.pow(power) * YEAR));
    let Some((step, first, count)) = STEPS
        .into_iter()
        .chain(years)
        .map(|step| {
            let first = from.div_euclid(step) + i128::from(from.rem_euclid(step) != 0);
            (step, first, to.div_euclid(step) - first + 1)
        })
        .find(|(_, _, count)| *count <= most)
        .filter(|(_, _, count)| *count > 0)
    else {
        return vec![TimeTick {
            at: start,
            label: label(start, MILLISECOND, None),
        }];
    };
    let mut ticks: Vec<TimeTick> = Vec::new();
    for at in (0..count).filter_map(|index| instant((first + index) * step)) {
        let day_before = ticks.last().map(|tick| date(tick.at));
        ticks.push(TimeTick {
            at,
            label: label(at, step, day_before),
        });
    }
    ticks
}

/// Nanoseconds since 1970: every instant fits in an i128.
fn nanos(at: UtcTimestamp) -> i128 {
    i128::from(at.unix_seconds()) * SECOND + i128::from(at.subsec_nanos())
}

fn instant(nanos: i128) -> Option<UtcTimestamp> {
    let seconds = i64::try_from(nanos.div_euclid(SECOND)).ok()?;
    UtcTimestamp::from_unix(seconds, u32::try_from(nanos.rem_euclid(SECOND)).ok()?)
}

/// `at` as written in UTC, as far as `step` needs, with the date unless it
/// is `day_before`'s.
fn label(at: UtcTimestamp, step: i128, day_before: Option<String>) -> String {
    let day = date(at);
    // `YYYY-MM-DDTHH:MM:SS[.fraction]Z`.
    let written = at.to_string();
    let clock = written.split_once('T').map_or("", |(_, clock)| clock);
    let time = match step {
        step if step >= DAY => return day,
        step if step >= MINUTE => clock.get(..5).unwrap_or(clock).to_owned(),
        step if step >= SECOND => clock.get(..8).unwrap_or(clock).to_owned(),
        _ => format!(
            "{}.{:03}",
            clock.get(..8).unwrap_or(clock),
            at.subsec_nanos() / 1_000_000
        ),
    };
    if day_before.as_ref() == Some(&day) {
        time
    } else {
        format!("{day} {time}")
    }
}

/// The date of `at` in UTC, as `YYYY-MM-DD`.
fn date(at: UtcTimestamp) -> String {
    let written = at.to_string();
    written
        .split_once('T')
        .map_or(written.clone(), |(date, _)| date.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 2026-03-01 00:00:00 UTC plus `seconds` and `nanos`.
    fn at(seconds: i64, nanos: u32) -> UtcTimestamp {
        UtcTimestamp::from_unix(1_772_323_200 + seconds, nanos).unwrap_or_else(|| panic!("instant"))
    }

    fn labels(ticks: &[TimeTick]) -> Vec<&str> {
        ticks.iter().map(|tick| tick.label.as_str()).collect()
    }

    #[test]
    fn ticks_are_round_times_in_utc() {
        // 09:14:50 to 09:16:10: every 15 s fits six, every 10 s does not.
        let ticks = time_ticks(at(33_290, 0), at(33_370, 0), 6);
        assert_eq!(
            labels(&ticks),
            [
                "2026-03-01 09:15:00",
                "09:15:15",
                "09:15:30",
                "09:15:45",
                "09:16:00"
            ]
        );
        assert_eq!(ticks[0].at, at(33_300, 0));
        // Less than a second: milliseconds.
        let ticks = time_ticks(at(0, 1_000_000), at(0, 9_000_000), 4);
        assert_eq!(
            labels(&ticks),
            [
                "2026-03-01 00:00:00.002",
                "00:00:00.004",
                "00:00:00.006",
                "00:00:00.008"
            ]
        );
        // Days: dates alone.
        let ticks = time_ticks(at(0, 0), at(3 * 86_400, 0), 4);
        assert_eq!(
            labels(&ticks),
            ["2026-03-01", "2026-03-02", "2026-03-03", "2026-03-04"]
        );
    }

    #[test]
    fn a_date_appears_where_the_day_changes() {
        // 22:00 to 02:00 the next day, every hour.
        let ticks = time_ticks(at(-2 * 3_600, 0), at(2 * 3_600, 0), 5);
        assert_eq!(
            labels(&ticks),
            [
                "2026-02-28 22:00",
                "23:00",
                "2026-03-01 00:00",
                "01:00",
                "02:00"
            ]
        );
    }

    #[test]
    fn ticks_of_a_huge_and_a_1ms_range_do_not_overflow() {
        let first = UtcTimestamp::from_unix(i64::MIN, 0).unwrap_or_else(|| panic!("min"));
        let last = UtcTimestamp::from_unix(i64::MAX, 999_999_999).unwrap_or_else(|| panic!("max"));
        let ticks = time_ticks(first, last, 8);
        assert!((1..=8).contains(&ticks.len()), "{ticks:?}");
        assert!(ticks.windows(2).all(|pair| pair[0].at < pair[1].at));
        // One millisecond.
        let ticks = time_ticks(at(0, 0), at(0, 1_000_000), 8);
        assert_eq!(labels(&ticks), ["2026-03-01 00:00:00.000", "00:00:00.001"]);
        // Nothing between: the start alone.
        let ticks = time_ticks(at(0, 5), at(0, 5), 8);
        assert_eq!(ticks.len(), 1);
        assert!(time_ticks(at(0, 0), at(1, 0), 0).is_empty());
        // Backwards: none.
        assert!(time_ticks(at(1, 0), at(0, 0), 8).is_empty());
    }
}
