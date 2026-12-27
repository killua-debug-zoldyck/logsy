use std::time::Duration;

use logsy_parser::{Nearest, Timeline, TimelineCap, TimelineConfig, TimelineFilter};

use crate::support::{Log, at, build, build_with, must, query, texts};

/// For each source: the text of its nearest event and the distance in
/// seconds, or what there is instead.
fn nearest(logs: &[&Log], timeline: &Timeline, seconds: i64) -> Vec<String> {
    let all = texts(logs, timeline);
    timeline
        .nearest(at(seconds))
        .iter()
        .zip(logs)
        .map(|(found, log)| {
            assert_eq!(found.source, log.id);
            match found.nearest {
                Nearest::Event {
                    index,
                    distance,
                    beyond_cap,
                } => {
                    let note = if beyond_cap { " ?" } else { "" };
                    format!("{} @{}{note}", all[index], distance.as_secs())
                }
                Nearest::NoTimedEvents => "no times".to_owned(),
                Nearest::Unknown => "unknown".to_owned(),
            }
        })
        .collect()
}

#[test]
fn each_source_gives_its_nearest_event_and_the_distance() {
    let a = Log::new(1, "100 INFO a1\n110 INFO a2\n");
    let b = Log::new(2, "0 INFO b1\n");
    let logs = [&a, &b];
    let timeline = build(&logs, &TimelineFilter::default());
    for (time, of_a, of_b) in [
        (100, "100 INFO a1 @0", "0 INFO b1 @100"),
        (104, "100 INFO a1 @4", "0 INFO b1 @104"),
        (106, "110 INFO a2 @4", "0 INFO b1 @106"),
        (500, "110 INFO a2 @390", "0 INFO b1 @500"),
        (-5, "100 INFO a1 @105", "0 INFO b1 @5"),
    ] {
        assert_eq!(nearest(&logs, &timeline, time), [of_a, of_b], "{time}");
    }
}

#[test]
fn equally_near_events_are_decided_by_a_rule() {
    let log = Log::new(1, "100 INFO a\n100 INFO b\n110 INFO c\n110 INFO d\n");
    let timeline = build(&[&log], &TimelineFilter::default());
    let found = |time| nearest(&[&log], &timeline, time).concat();
    // At the time itself: the first in the list.
    assert_eq!(found(100), "100 INFO a @0");
    // As near before as after: the one before. Of several at that time, the
    // one closest in the list.
    assert_eq!(found(105), "100 INFO b @5");
    assert_eq!(found(106), "110 INFO c @4");
}

#[test]
fn an_event_out_of_order_counts_at_its_true_time() {
    let log = Log::new(1, "100 INFO a\n900 INFO b\n200 INFO late\n");
    let timeline = build(&[&log], &TimelineFilter::default());
    assert_eq!(nearest(&[&log], &timeline, 210), ["200 INFO late @10"]);
}

#[test]
fn a_source_without_times_says_so_and_untimed_events_are_never_nearest() {
    let a = Log::new(1, "no time\nnone either\n");
    let b = Log::new(2, "head\n100 INFO b\nstray\n");
    let empty = Log::new(3, "");
    let logs = [&a, &b, &empty];
    let timeline = build(&logs, &TimelineFilter::default());
    assert_eq!(
        nearest(&logs, &timeline, 100),
        ["no times", "100 INFO b @0", "no times"]
    );
    assert_eq!(nearest(&logs, &timeline, 101)[1], "100 INFO b @1");
}

#[test]
fn only_shown_events_are_found() {
    let log = Log::new(1, "100 INFO x\n105 INFO y\n120 INFO x\n");
    let filter = TimelineFilter {
        text: Some(query("x")),
        ..TimelineFilter::default()
    };
    let timeline = build(&[&log], &filter);
    assert_eq!(nearest(&[&log], &timeline, 106), ["100 INFO x @6"]);
}

#[test]
fn a_timeline_cut_at_its_cap_says_where_a_nearer_event_may_be_missing() {
    let a = Log::new(1, "100 INFO a1\n101 INFO a2\n200 INFO a3\n");
    let b = Log::new(2, "150 INFO b1\n");
    let logs = [&a, &b];
    let config = TimelineConfig {
        cap: must(TimelineCap::new(2)),
        ..TimelineConfig::default()
    };
    // Kept: a1 and a2. Every event that was cut is at 101 or later.
    let timeline = build_with(&logs, &TimelineFilter::default(), &config);
    assert_eq!(
        nearest(&logs, &timeline, 100),
        ["100 INFO a1 @0", "unknown"]
    );
    assert_eq!(nearest(&logs, &timeline, 99)[0], "100 INFO a1 @1");
    assert_eq!(nearest(&logs, &timeline, 180)[0], "101 INFO a2 @79 ?");
}

#[test]
fn distances_are_exact_to_the_nanosecond_and_never_overflow() {
    let early = must(logsy_parser::UtcTimestamp::from_unix(i64::MIN, 999_999_999).ok_or("x"));
    let late = must(logsy_parser::UtcTimestamp::from_unix(i64::MAX, 1).ok_or("x"));
    let expected = Duration::new(u64::MAX - 1, 2);
    assert_eq!(early.distance(late), expected);
    assert_eq!(late.distance(early), expected);
    assert_eq!(at(5).distance(at(5)), Duration::ZERO);
}
