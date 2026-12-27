//! How many buckets: one event, none, years, and a range too wide.

use logsy_app::{FrequencyChoice, FrequencyStage};
use logsy_parser::{TimeRange, UtcTimestamp};

use crate::support::{Bench, must, some, text_in_utc, text_line};

#[test]
fn one_event_gives_one_bucket() {
    let mut bench = Bench::new();
    bench.log("a.log", &text_line(7, "WARN", "alone"), text_in_utc());
    bench.count();
    let counted = bench.counted();
    let frequency = some(counted.frequency());
    assert_eq!(frequency.buckets().len(), 1);
    assert_eq!(frequency.buckets()[0].total(), 1);
    assert!(!counted.has_no_times());
    assert_eq!(counted.window().range(), 0..1);
}

#[test]
fn empty_file_and_no_timed_events_say_so() {
    let mut bench = Bench::new();
    bench.log("empty.log", "", text_in_utc());
    bench.log("plain.log", "no time\nnor here\n", text_in_utc());
    bench.count();
    let counted = bench.counted();
    assert!(counted.has_no_times());
    assert!(counted.frequency().is_none());
    assert!(counted.values(0..1).is_none());
    assert_eq!(counted.window().range(), 0..0);
    assert!(counted.failed().is_empty());
}

#[test]
fn a_range_of_years_stays_within_the_bucket_limit() {
    let mut bench = Bench::new();
    let text = [
        "2000-01-01 00:00:00.000 INFO old\n".to_owned(),
        text_line(0, "INFO", "new"),
    ]
    .concat();
    bench.log("a.log", &text, text_in_utc());
    bench.count();
    let frequency = some(bench.counted().frequency());
    assert!(
        frequency.buckets().len() <= 240,
        "{}",
        frequency.buckets().len()
    );
    let total: u64 = frequency
        .buckets()
        .iter()
        .map(|bucket| bucket.total())
        .sum();
    assert_eq!(total, 2);
}

#[test]
fn a_range_too_wide_is_an_error_not_a_panic() {
    let mut bench = Bench::new();
    bench.log("a.log", &text_line(0, "INFO", "x"), text_in_utc());
    let year = |year: i64| some(UtcTimestamp::from_unix((year - 1970) * 31_556_952, 0));
    bench.count_with(FrequencyChoice {
        range: Some(must(TimeRange::new(year(0), year(9999)))),
        ..FrequencyChoice::default()
    });
    let stage = bench.active().stage().clone();
    assert!(
        matches!(&stage, FrequencyStage::Failed(why) if why.contains("shorter range")),
        "{stage:?}"
    );
}
