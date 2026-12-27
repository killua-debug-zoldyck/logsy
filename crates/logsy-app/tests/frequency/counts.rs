//! Per bucket: the total, by severity and for the query, worked out by hand.

use logsy_parser::Severity;

use crate::support::{Bench, at, forty_minutes_for, json, json_line, some, text_in_utc, text_line};

#[test]
fn counts_per_bucket_total_severity_and_query_are_as_written() {
    let mut bench = Bench::new();
    let text = [
        text_line(1, "ERROR", "timeout one"),
        text_line(2, "INFO", "fine"),
        text_line(5, "WARN", "slow"),
        // A line of the WARN event: it matches, and the event counts once.
        "    caused by a timeout, and another timeout\n".to_owned(),
        text_line(12, "FATAL", "disk full"),
        text_line(13, "NOTALEVEL", "odd"),
    ]
    .concat();
    bench.log("a.log", &text, text_in_utc());
    let lines = [
        json_line(3, "error", "timeout two"),
        json_line(15, "debug", "timeout three"),
        json_line(16, "trace", "deep"),
    ]
    .concat();
    bench.log("b.json", &lines, json());
    bench.count_with(forty_minutes_for(Some("timeout")));
    let counted = bench.counted();
    assert!(counted.has_query());

    // 09:15:00 to 09:15:10.
    let first = some(counted.values(0..1));
    assert_eq!((first.start, first.end), (at(0), at(10)));
    assert_eq!(first.total, 4);
    assert_eq!(first.level(Severity::Error), 2);
    assert_eq!(first.level(Severity::Info), 1);
    assert_eq!(first.level(Severity::Warning), 1);
    assert_eq!(first.no_level, 0);
    assert_eq!(first.query, Some(3));

    // 09:15:10 to 09:15:20.
    let second = some(counted.values(1..2));
    assert_eq!(second.total, 4);
    assert_eq!(second.level(Severity::Critical), 1);
    assert_eq!(second.level(Severity::Debug), 1);
    assert_eq!(second.level(Severity::Trace), 1);
    assert_eq!(second.no_level, 1);
    assert_eq!(second.query, Some(1));

    // Both, as a stretch: the sums.
    let both = some(counted.values(0..2));
    assert_eq!((both.start, both.end), (at(0), at(20)));
    assert_eq!(both.total, 8);
    assert_eq!(both.level(Severity::Error), 2);
    assert_eq!(both.query, Some(4));
    // Every level and no level add up to the total.
    let levels: u64 = Severity::ALL.iter().map(|level| both.level(*level)).sum();
    assert_eq!(levels + both.no_level, both.total);

    let empty = some(counted.values(2..3));
    assert_eq!((empty.total, empty.query), (0, Some(0)));
    assert!(counted.values(239..241).is_none());
    assert!(counted.values(3..3).is_none());
}

#[test]
fn an_event_on_a_bucket_edge_counts_in_the_later_one() {
    let mut bench = Bench::new();
    let text = [text_line(10, "INFO", "edge"), text_line(19, "INFO", "in")].concat();
    bench.log("a.log", &text, text_in_utc());
    bench.count_with(forty_minutes_for(None));
    let counted = bench.counted();
    assert_eq!(some(counted.values(0..1)).total, 0);
    assert_eq!(some(counted.values(1..2)).total, 2);
    assert_eq!(some(counted.values(1..2)).query, None);
}

#[test]
fn range_start_is_in_and_end_is_out() {
    let mut bench = Bench::new();
    let text = [
        text_line(0, "INFO", "start"),
        text_line(2_400, "INFO", "end"),
    ]
    .concat();
    bench.log("a.log", &text, text_in_utc());
    bench.count_with(forty_minutes_for(None));
    let counted = bench.counted();
    assert_eq!(some(counted.values(0..1)).total, 1);
    assert_eq!(some(counted.values(239..240)).total, 0);
    assert_eq!(some(counted.frequency()).outside_range(), 1);
}

#[test]
fn events_outside_the_range_are_counted() {
    let mut bench = Bench::new();
    // 09:14:00, before; 09:56:00, after.
    let text = [
        "2026-03-01 09:14:00.000 INFO before\n".to_owned(),
        text_line(5, "INFO", "in"),
        text_line(2_460, "INFO", "after"),
    ]
    .concat();
    bench.log("a.log", &text, text_in_utc());
    bench.count_with(forty_minutes_for(None));
    let counted = bench.counted();
    let frequency = some(counted.frequency());
    assert_eq!(frequency.outside_range(), 2);
    assert_eq!(some(counted.values(0..240)).total, 1);
}

#[test]
fn missing_invalid_and_unplaced_times_are_counted() {
    let mut bench = Bench::new();
    let text = [
        // Before the first record: an event of its own, without a time.
        "a first line without a time\n".to_owned(),
        text_line(1, "INFO", "placed"),
        "2026-13-01 09:15:02.000 INFO no such month\n".to_owned(),
    ]
    .concat();
    bench.log("a.log", &text, text_in_utc());
    bench.log(
        "b.log",
        &text_line(3, "INFO", "where"),
        crate::support::text_without_zone(),
    );
    bench.count_with(forty_minutes_for(None));
    let counted = bench.counted();
    let untimed = some(counted.frequency()).untimed();
    assert_eq!(
        (untimed.missing, untimed.invalid, untimed.unplaced),
        (1, 1, 1),
        "{untimed:?}"
    );
    assert_eq!(some(counted.values(0..240)).total, 1);
}
