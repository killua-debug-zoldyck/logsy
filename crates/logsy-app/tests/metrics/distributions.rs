//! The distribution of a series' values, read only once a histogram
//! or a heatmap is asked for: every value in range in the bin whose edges
//! hold it, round edges around the lowest and the highest, and exact totals.

use logsy_analytics::ValueHistogram;
use logsy_app::{MetricsShape, Progress};

use crate::metric_support::{
    MetricsBench, capture, field, forty_minutes_of, metric_line, timed_profile,
};
use crate::support::{Bench, must, some};

/// The same numbers every run: `count` of them from `low` to below `high`.
pub fn numbers(count: usize, low: i64, high: i64) -> Vec<i64> {
    let mut state: u64 = 0x2545_F491_4F6C_DD1D;
    (0..count)
        .map(|_| {
            state = state
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            let span = u64::try_from(high - low).unwrap_or(1);
            low + i64::try_from((state >> 33) % span).unwrap_or(0)
        })
        .collect()
}

/// A log of `values` as `took`, one every 2 s from 09:15:00, and a line
/// out of the forty minutes, whose value is not in range.
pub fn log_of(values: &[i64]) -> Bench {
    let mut bench = Bench::new();
    let mut text: String = values
        .iter()
        .enumerate()
        .map(|(index, value)| {
            let seconds = u32::try_from(index * 2 % 2_400).unwrap_or(0);
            metric_line(seconds, &format!("took={value}ms"))
        })
        .collect();
    text.push_str(&crate::support::text_line(2_500, "INFO", "took=99999ms"));
    bench.log("a.log", &text, timed_profile());
    bench
}

/// The count of each bin as worked out here, from the bins' own edges.
fn reference(histogram: &ValueHistogram, values: &[i64]) -> Vec<u64> {
    let bins = histogram.bins();
    let mut counts = vec![0; bins.len()];
    for value in values {
        let value = *value as f64;
        let index = (0..bins.len()).find(|index| {
            let (low, high) = some(bins.range(*index));
            low <= value && value < high
        });
        counts[some(index)] += 1;
    }
    counts
}

#[test]
fn the_lines_read_no_distribution_and_a_histogram_reads_one_with_exact_counts() {
    let values = numbers(1_000, -250, 750);
    let mut bench = log_of(&values);
    bench.chart(forty_minutes_of(vec![field("took", "took")]));
    assert_eq!(bench.read().shape(), MetricsShape::Lines);
    assert!(bench.read().series()[0].distribution().is_none());
    bench.bench().set_metrics_shape(MetricsShape::Histogram);
    bench.wait_for_metrics();
    let read = bench.read();
    assert_eq!(read.shape(), MetricsShape::Histogram);
    let series = &read.series()[0];
    let distribution = must(some(series.distribution()).as_ref());
    let histogram = distribution.histogram();
    // Round edges, from at or below the lowest to above the highest.
    let (first, _) = some(histogram.bins().range(0));
    let (_, last) = some(histogram.bins().range(histogram.bins().len() - 1));
    assert!(first <= -250.0 && first % 50.0 == 0.0, "{first}");
    assert!(last > 749.0 && last % 50.0 == 0.0, "{last}");
    assert!((10..=30).contains(&histogram.bins().len()));
    assert_eq!(histogram.counts(), reference(histogram, &values).as_slice());
    // Every value in range, none below or above, the one out of range not.
    assert_eq!((histogram.below(), histogram.above()), (0, 0));
    assert_eq!(histogram.total(), 1_000);
    assert_eq!(histogram.total(), series.summary().total_count());
}

#[test]
fn going_back_to_the_lines_keeps_the_distribution_without_reading_again() {
    let mut bench = log_of(&numbers(50, 0, 10));
    bench.chart(forty_minutes_of(vec![field("took", "took")]));
    bench.bench().set_metrics_shape(MetricsShape::Histogram);
    bench.wait_for_metrics();
    let revision = bench.read().revision();
    bench.bench().set_metrics_shape(MetricsShape::Lines);
    bench.frames_for_a_while();
    bench.bench().set_metrics_shape(MetricsShape::Histogram);
    bench.frames_for_a_while();
    assert_eq!(bench.read().revision(), revision);
    assert!(bench.read().series()[0].distribution().is_some());
    // A new reading keeps the shape and reads the distribution again.
    bench
        .bench()
        .set_metrics_choice(forty_minutes_of(vec![field("t", "took")]));
    bench.wait_for_metrics();
    assert_ne!(bench.read().revision(), revision);
    assert_eq!(bench.read().shape(), MetricsShape::Histogram);
    assert!(bench.read().series()[0].distribution().is_some());
}

#[test]
fn the_distribution_is_one_more_pass_of_each_metric() {
    let mut bench = log_of(&numbers(200, 0, 10));
    let length = must(std::fs::metadata(bench.folder.join("a.log"))).len();
    bench.chart(forty_minutes_of(vec![
        field("a", "took"),
        field("b", "took"),
    ]));
    bench.bench().set_metrics_shape(MetricsShape::Histogram);
    bench.wait_for_metrics();
    let done = Progress {
        completed: 4 * length,
        total: Some(4 * length),
    };
    assert_eq!(bench.read().progress(), done);
}

#[test]
fn one_value_many_times_is_one_bin_and_a_series_without_values_says_so() {
    let mut bench = Bench::new();
    let text: String = (0..30)
        .map(|index| metric_line(index, "took=7ms ratio=0.1"))
        .collect();
    bench.log("a.log", &text, timed_profile());
    bench.chart(forty_minutes_of(vec![
        field("took", "took"),
        capture("none", r"absent=(?<a>\d+)", "a", "integer"),
        capture("ratio", r"ratio=(?<r>[0-9.]+)", "r", "float"),
    ]));
    bench.bench().set_metrics_shape(MetricsShape::Histogram);
    bench.wait_for_metrics();
    let series = bench.read().series();
    let took = must(some(series[0].distribution()).as_ref()).histogram();
    assert_eq!(took.counts().iter().filter(|count| **count > 0).count(), 1);
    assert_eq!(took.counts().iter().sum::<u64>(), 30);
    let none = some(series[1].distribution());
    assert_eq!(
        none.as_ref().err().map(String::as_str),
        Some("it has no values in the range")
    );
    // A float that is not exact in binary is still in the bin that holds it.
    let ratio = must(some(series[2].distribution()).as_ref()).histogram();
    assert_eq!(ratio.counts().iter().sum::<u64>(), 30);
    assert_eq!((ratio.below(), ratio.above()), (0, 0));
}

#[test]
fn a_histogram_asked_for_while_the_lines_are_read_is_not_answered_by_that_reading() {
    let mut bench = log_of(&numbers(20_000, 0, 1_000));
    must(bench.bench().open_metrics());
    bench
        .bench()
        .set_metrics_choice(forty_minutes_of(vec![field("took", "took")]));
    assert_eq!(bench.metrics().stage(), &logsy_app::MetricsStage::Reading);
    bench.bench().set_metrics_shape(MetricsShape::Histogram);
    bench.wait_for_metrics();
    let histogram = must(some(bench.read().series()[0].distribution()).as_ref()).histogram();
    assert_eq!(histogram.total(), 20_000);
    // A shape asked for before anything is read is read with the first.
    let mut other = log_of(&numbers(10, 0, 5));
    must(other.bench().open_metrics());
    other.bench().set_metrics_shape(MetricsShape::Histogram);
    other
        .bench()
        .set_metrics_choice(forty_minutes_of(vec![field("took", "took")]));
    other.wait_for_metrics();
    assert!(other.read().series()[0].distribution().is_some());
}
