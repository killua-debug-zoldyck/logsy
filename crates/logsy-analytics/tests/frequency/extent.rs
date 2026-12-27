//! The first and last placed instant of several sources, and the progress of
//! both passes over them.

use std::cell::Cell;

use logsy_analytics::{EventExtent, FrequencyOutcome};
use logsy_model::CancellationToken;

use logsy_parser::{ParserProfile, ProfileLimits, UntimedCounts};

use crate::support::{
    TempPath, at, buckets, count_with_progress, extent, extent_and_untimed, must, profile,
};

/// `count` lines one second apart from `first` seconds after 09:15:00.
fn lines(first: i64, count: i64) -> String {
    (first..first + count)
        .map(|second| {
            let at = 9 * 3_600 + 15 * 60 + second;
            let (hour, minute, second) = (at / 3_600, at / 60 % 60, at % 60);
            format!("2026-03-01 {hour:02}:{minute:02}:{second:02}.000 INFO line\n")
        })
        .collect()
}

#[test]
fn first_and_last_placed_instant_over_sources() {
    let early = TempPath::with_bytes(
        "early",
        b"2026-03-01 09:15:05.000 INFO b\n2026-03-01 09:15:02.000 INFO a\n",
    );
    let late = TempPath::with_bytes("late", b"2026-03-01 09:15:40.000 INFO c\n");
    let profile = profile();
    let (found, reports) = extent(
        &[(early.path(), &profile), (late.path(), &profile)],
        &CancellationToken::new(),
        |_| {},
    );
    // Out of order within a source: the smallest and largest, not the first
    // and last line.
    assert_eq!(
        found,
        Some(EventExtent {
            first: at(2),
            last: at(40)
        })
    );
    assert!(matches!(
        reports[0].result,
        Ok(FrequencyOutcome::Counted { events: 2 })
    ));
    assert!(matches!(
        reports[1].result,
        Ok(FrequencyOutcome::Counted { events: 1 })
    ));
}

#[test]
fn untimed_events_do_not_widen_it() {
    let path = TempPath::with_bytes(
        "untimed",
        b"no time here\n2026-03-01 09:15:03.000 INFO a\n2026-13-01 09:15:09.000 INFO bad\n",
    );
    let profile = profile();
    let (found, _) = extent(
        &[(path.path(), &profile)],
        &CancellationToken::new(),
        |_| {},
    );
    assert_eq!(
        found,
        Some(EventExtent {
            first: at(3),
            last: at(3)
        })
    );
}

#[test]
fn events_without_a_place_are_counted_by_reason_also_when_none_has_one() {
    // The profile of the tests without its zone.
    let text = "schema_version = 1\nname = \"f\"\n\
                [timestamp]\npattern = '^(?<timestamp>\\d{4}-\\d{2}-\\d{2} \\d{2}:\\d{2}:\\d{2}\\.\\d{3})'\n\
                format = \"%Y-%m-%d %H:%M:%S.%f\"\n";
    let zoneless = must(
        ParserProfile::parse(text, &ProfileLimits::default()),
        "profile",
    );
    let path = TempPath::with_bytes(
        "unplaced",
        b"no time here\n2026-03-01 09:15:03.000 INFO a\n2026-13-01 09:15:09.000 INFO bad\n\
          2026-03-01 09:15:04.000 INFO b\n",
    );
    let (found, untimed, _) = extent_and_untimed(
        &[(path.path(), &zoneless)],
        &CancellationToken::new(),
        |_| {},
    );
    assert_eq!(found, None);
    let expected = UntimedCounts {
        missing: 1,
        invalid: 1,
        unplaced: 2,
    };
    assert_eq!(untimed, expected);
    let (found, untimed, _) = extent_and_untimed(
        &[(path.path(), &profile())],
        &CancellationToken::new(),
        |_| {},
    );
    assert!(found.is_some());
    let expected = UntimedCounts {
        missing: 1,
        invalid: 1,
        unplaced: 0,
    };
    assert_eq!(untimed, expected);
}

#[test]
fn no_events_or_none_timed_gives_none() {
    let empty = TempPath::with_bytes("empty", b"");
    let untimed = TempPath::with_bytes("none-timed", b"just text\nmore text\n");
    let profile = profile();
    let (found, reports) = extent(
        &[(empty.path(), &profile), (untimed.path(), &profile)],
        &CancellationToken::new(),
        |_| {},
    );
    assert_eq!(found, None);
    assert!(matches!(
        reports[0].result,
        Ok(FrequencyOutcome::Counted { events: 0 })
    ));
}

#[test]
fn a_failing_source_does_not_stop_it() {
    let broken = TempPath::with_bytes("broken", lines(0, 3_000).as_bytes());
    let good = TempPath::with_bytes("good", b"2026-03-01 11:00:00.000 INFO late\n");
    let profile = profile();
    // It is cut short while it is read.
    let cut = Cell::new(false);
    let (found, reports) = extent(
        &[(broken.path(), &profile), (good.path(), &profile)],
        &CancellationToken::new(),
        |_| {
            if !cut.replace(true) {
                must_write(broken.path(), "2026-03-01 09:15:00.000 INFO x\n");
            }
        },
    );
    assert!(cut.get());
    assert!(reports[0].result.is_err(), "{:?}", reports[0]);
    assert!(matches!(
        reports[1].result,
        Ok(FrequencyOutcome::Counted { events: 1 })
    ));
    // What was read before the failure still counts.
    assert_eq!(found.map(|found| found.first), Some(at(0)));
    assert_eq!(found.map(|found| found.last), Some(at(6_300)));
}

#[test]
fn cancellation() {
    let path = TempPath::with_bytes("cancelled", lines(0, 10).as_bytes());
    let profile = profile();
    let cancel = CancellationToken::new();
    cancel.cancel();
    let (found, reports) = extent(&[(path.path(), &profile)], &cancel, |_| {});
    assert_eq!(found, None);
    assert!(matches!(reports[0].result, Ok(FrequencyOutcome::Cancelled)));
}

#[test]
fn progress_reaches_the_total() {
    let first = lines(0, 2_500);
    let second = lines(2_500, 10);
    let one = TempPath::with_bytes("progress-1", first.as_bytes());
    let two = TempPath::with_bytes("progress-2", second.as_bytes());
    let total = u64::try_from(first.len() + second.len()).unwrap_or(u64::MAX);
    let profile = profile();
    let sources = [(one.path(), &profile), (two.path(), &profile)];

    let mut seen = Vec::new();
    extent(&sources, &CancellationToken::new(), |read| seen.push(read));
    assert_progress(&seen, total, first.len());

    let mut seen = Vec::new();
    count_with_progress(
        &sources,
        buckets(3_000, 60),
        &[],
        &CancellationToken::new(),
        |read| seen.push(read),
    );
    assert_progress(&seen, total, first.len());
}

/// Every 1,024 events and after each source, never back, up to `total`.
fn assert_progress(seen: &[u64], total: u64, first_len: usize) {
    // 2,500 events: twice within the first source, after it, after the
    // second.
    assert_eq!(seen.len(), 4, "{seen:?}");
    assert!(seen.windows(2).all(|pair| pair[0] < pair[1]), "{seen:?}");
    assert_eq!(u64::try_from(first_len).ok(), seen.get(2).copied());
    assert_eq!(seen.last(), Some(&total));
}

fn must_write(path: &std::path::Path, text: &str) {
    if let Err(error) = std::fs::write(path, text) {
        panic!("rewrite: {error}");
    }
}
