//! The series are the values as written: per bucket, exactly, with gaps
//! where there are none, and what was not a value counted apart.

use logsy_analytics::{MetricValue, QUANTILE_METHOD};
use logsy_app::MetricLine;
use logsy_parser::Unit;

use crate::metric_support::{
    MetricsBench, capture, field, forty_minutes_of, metric_line, timed_profile,
};
use crate::support::{Bench, at, some};

fn values_log() -> Bench {
    let mut bench = Bench::new();
    let text = [
        metric_line(1, "took=10ms ratio=0.5"),
        metric_line(3, "took=30ms"),
        metric_line(12, "took=7ms ratio=1.25"),
        // Bucket 2, from 09:15:20, has no value at all.
        metric_line(25, "no value here"),
        metric_line(27, "took=fastms"),
        metric_line(35, "took=-5ms"),
    ]
    .concat();
    bench.log("a.log", &text, timed_profile());
    bench
}

#[test]
fn every_bucket_holds_its_values_as_written_and_a_gap_stays_empty() {
    let mut bench = values_log();
    bench.chart(forty_minutes_of(vec![
        field("took", "took"),
        capture("ratio", r"ratio=(?<r>[0-9.]+)", "r", "float"),
    ]));
    let read = bench.read();
    assert_eq!(read.bucket_count(), 240);
    let series = read.series();
    assert_eq!(series.len(), 2);
    let took = &series[0];
    assert_eq!(took.name(), "took");
    assert_eq!(took.unit(), Some(Unit::Milliseconds));
    let buckets = took.summary().buckets();
    let stats = |index: usize| buckets[index].stats();
    assert_eq!(stats(0).count(), 2);
    assert_eq!(
        stats(0).min().map(|min| min.value),
        Some(MetricValue::Integer(10))
    );
    assert_eq!(
        stats(0).max().map(|max| max.value),
        Some(MetricValue::Integer(30))
    );
    assert_eq!(stats(0).mean(), Some(20.0));
    assert_eq!(stats(1).count(), 1);
    assert_eq!(stats(1).mean(), Some(7.0));
    // The gap is empty: no zero, nothing to join across.
    assert_eq!(stats(2).count(), 0);
    assert_eq!(stats(2).mean(), None);
    assert_eq!(read.line_value(0, 2, MetricLine::Mean), None);
    assert_eq!(read.line_value(0, 3, MetricLine::Mean), Some(-5.0));
    assert!(took.points().points().iter().all(|point| {
        let instant = point.timestamp.instant();
        !(at(20)..at(30)).contains(&instant)
    }));
    // Each record is counted once: four values, one without, one invalid.
    let counts = took.counts();
    assert_eq!(counts.records, 6);
    assert_eq!(counts.samples, 4);
    assert_eq!(counts.missing_values, 1);
    assert_eq!(counts.invalid_values, 1);
    let ratio = &series[1];
    assert_eq!(ratio.unit(), None);
    assert_eq!(ratio.summary().total_count(), 2);
    assert_eq!(ratio.summary().buckets()[1].stats().mean(), Some(1.25));
    assert!(!took.is_downsampled());
}

#[test]
fn many_values_are_drawn_as_the_extremes_of_each_bucket() {
    let mut bench = Bench::new();
    let text: String = (0..600)
        .map(|index| metric_line(index / 10, &format!("took={}ms", index % 97)))
        .collect();
    bench.log("a.log", &text, timed_profile());
    bench.chart(forty_minutes_of(vec![field("took", "took")]));
    let read = bench.read();
    let took = &read.series()[0];
    assert_eq!(took.summary().total_count(), 600);
    // 60 seconds are 6 buckets: at most two points each.
    assert!(took.points().points().len() <= 12);
    assert!(took.is_downsampled());
    // The drawn values are real ones, the extremes among them.
    let max = took.summary().buckets()[0].stats().max();
    let max = some(max).value;
    assert!(
        took.points()
            .points()
            .iter()
            .any(|point| point.value == max)
    );
}

#[test]
fn a_percentile_comes_with_its_method_and_error_bound() {
    let mut bench = values_log();
    bench.chart(forty_minutes_of(vec![field("took", "took")]));
    let read = bench.read();
    let (value, label) = some(read.percentile(0, 0, MetricLine::P50));
    // 10 and 30: the 0.5-quantile is the value of rank 0, within 1 %.
    assert!((value - 10.0).abs() <= 0.1, "{value}");
    assert_eq!(label.method, QUANTILE_METHOD);
    assert!(label.relative_accuracy > 0.0);
    assert!(
        label.to_string().contains("DDSketch estimate, within ±"),
        "{label}"
    );
    assert_eq!(read.line_value(0, 0, MetricLine::P50), Some(value));
    // An empty bucket has none; the mean is not a percentile.
    assert!(read.percentile(0, 2, MetricLine::P50).is_none());
    assert!(read.percentile(0, 0, MetricLine::Mean).is_none());
    assert_eq!(MetricLine::P95.quantile().map(|q| q.value()), Some(0.95));
}

#[test]
fn the_whole_time_of_the_events_is_charted_without_a_range() {
    let mut bench = values_log();
    let mut choice = forty_minutes_of(vec![field("took", "took")]);
    choice.range = None;
    bench.chart(choice);
    let read = bench.read();
    let total: u64 = read.series()[0].summary().total_count();
    assert_eq!(total, 4);
    assert_eq!(read.series()[0].summary().outside_range(), 0);
    let whole = some(read.time_range(0..read.bucket_count()));
    assert!(whole.start() <= at(1) && whole.end() > at(35), "{whole:?}");
}

#[test]
fn values_outside_the_range_are_counted_not_drawn() {
    let mut bench = values_log();
    let mut choice = forty_minutes_of(vec![field("took", "took")]);
    choice.range = Some(crate::support::range(10, 30));
    bench.chart(choice);
    let read = bench.read();
    let took = &read.series()[0];
    assert_eq!(took.summary().total_count(), 1);
    assert_eq!(took.summary().outside_range(), 3);
    assert_eq!(took.points().outside_range(), 3);
}

#[test]
fn the_view_spans_what_is_drawn_and_places_each_value_in_its_bucket() {
    let mut bench = values_log();
    bench.chart(forty_minutes_of(vec![
        field("took", "took"),
        capture("ratio", r"ratio=(?<r>[0-9.]+)", "r", "float"),
    ]));
    let read = bench.read();
    // The values: from -5 to 30, over both series.
    assert_eq!(read.span_in_view(MetricLine::Values), Some((-5.0, 30.0)));
    // The means: 20, 7 and -5 of took; 0.5 and 1.25 of ratio.
    assert_eq!(read.span_in_view(MetricLine::Mean), Some((-5.0, 20.0)));
    // 09:15:03 is 0.3 into bucket 0; 09:15:12 is 0.2 into bucket 1.
    assert_eq!(read.place(at(3)), Some((0, 0.3)));
    assert_eq!(read.place(at(12)), Some((1, 0.2)));
    assert_eq!(read.place(at(-1)), None);
    // Two units: none is common.
    assert_eq!(read.common_unit(), None);
    let sources: Vec<_> = read
        .read_sources()
        .map(|(_, label)| label.to_owned())
        .collect();
    assert_eq!(sources, ["a.log"]);
}

#[test]
fn the_view_spans_only_the_buckets_in_view() {
    let mut bench = values_log();
    bench.chart(forty_minutes_of(vec![field("took", "took")]));
    let metrics = some(bench.bench().metrics_mut());
    // Bucket 3 alone: -5.
    for _ in 0..10 {
        metrics.window_mut().zoom_in(3);
    }
    assert_eq!(metrics.window().range(), 3..4);
    assert_eq!(metrics.span_in_view(MetricLine::Values), Some((-5.0, -5.0)));
    assert_eq!(metrics.common_unit(), Some(Some(Unit::Milliseconds)));
    // Bucket 2, the gap, alone: nothing to span.
    metrics.window_mut().pan(-1);
    assert_eq!(metrics.span_in_view(MetricLine::Mean), None);
}
