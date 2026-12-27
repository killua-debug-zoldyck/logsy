//! Which sources a metric is read from: one it does not apply to is listed
//! with the reason for that metric, and the others stay.

use logsy_app::MetricsTab;
use logsy_parser::Unit;

use crate::metric_support::{
    MetricsBench, capture, field, forty_minutes_of, metric_line, profile, timed_profile,
};
use crate::support::{Bench, text_in_utc};

#[test]
fn a_source_without_the_field_is_listed_for_that_metric_only() {
    let mut bench = Bench::new();
    bench.log("a.log", &metric_line(1, "took=4ms"), timed_profile());
    let plain = bench.log("b.log", &metric_line(2, "took=9ms"), text_in_utc());
    bench.chart(forty_minutes_of(vec![
        field("took", "took"),
        capture("raw", r"took=(?<t>\d+)ms", "t", "integer"),
    ]));
    let read = bench.read();
    let [took, raw] = read.series() else {
        panic!("two series");
    };
    assert_eq!(took.summary().total_count(), 1);
    let [skipped] = took.not_applied() else {
        panic!("{:?}", took.not_applied());
    };
    assert_eq!(skipped.source, plain);
    assert_eq!(skipped.label, "b.log");
    assert!(skipped.reason.contains("took"), "{}", skipped.reason);
    // The capture reads both, and nothing failed.
    assert_eq!(raw.summary().total_count(), 2);
    assert!(raw.not_applied().is_empty());
    assert!(read.failed().is_empty());
}

#[test]
fn a_source_whose_field_has_another_unit_is_left_out_of_that_metric() {
    let mut bench = Bench::new();
    bench.log("a.log", &metric_line(1, "took=4ms"), timed_profile());
    let seconds = bench.log("b.log", &metric_line(2, "took=9ms"), profile("s"));
    bench.chart(forty_minutes_of(vec![field("took", "took")]));
    let read = bench.read();
    let took = &read.series()[0];
    assert_eq!(took.unit(), Some(Unit::Milliseconds));
    assert_eq!(took.summary().total_count(), 1);
    let [skipped] = took.not_applied() else {
        panic!("{:?}", took.not_applied());
    };
    assert_eq!(skipped.source, seconds);
    assert!(
        skipped.reason.contains("s") && skipped.reason.contains("ms"),
        "{}",
        skipped.reason
    );
}

#[test]
fn the_source_choice_limits_the_series_and_one_without_profile_is_left_out() {
    let mut bench = Bench::new();
    let a = bench.log("a.log", &metric_line(1, "took=4ms"), timed_profile());
    bench.log("b.log", &metric_line(2, "took=9ms"), timed_profile());
    let path = bench.write("c.log", &metric_line(3, "took=1ms"));
    crate::support::must(bench.bench().session_mut().open(&path));
    bench.settle();
    bench.chart(MetricsTab {
        sources: Some([a].into()),
        ..forty_minutes_of(vec![field("took", "took")])
    });
    assert_eq!(bench.read().series()[0].summary().total_count(), 1);
    bench.chart(forty_minutes_of(vec![field("took", "took")]));
    let read = bench.read();
    assert_eq!(read.series()[0].summary().total_count(), 2);
    let left: Vec<_> = read
        .left_out()
        .iter()
        .map(|one| one.label.as_str())
        .collect();
    assert_eq!(left, ["c.log"]);
}
