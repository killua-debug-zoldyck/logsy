use logsy_analytics::{AggregationLimits, MetricAggregator, MetricValue, Quantile};
use logsy_parser::Unit;
use logsy_workspace::ChartData;

use crate::support::{COUNTS, at, buckets, export, must, sample};

fn quantiles() -> [Quantile; 2] {
    [0.5, 0.99].map(|value| must(Quantile::new(value)))
}

#[test]
fn every_bucket_is_a_row_with_the_engines_exact_numbers() {
    let limits = AggregationLimits::default();
    let mut aggregator = MetricAggregator::new(buckets(2_500, 1_000), &limits);
    for (millis, value, line) in [
        (0, MetricValue::Integer(9_007_199_254_740_993), 1),
        (10, MetricValue::Integer(-5), 2),
        (999, MetricValue::Float(0.1), 3),
        (2_400, MetricValue::Float(1e300), 4),
        (9_000, MetricValue::Integer(1), 5),
    ] {
        aggregator.add(&sample(millis, value, line));
    }
    let series = aggregator.finish();
    let quantiles = quantiles();
    let (data, about) = export(ChartData::MetricSeries {
        metric: "queue_depth",
        unit: Unit::from_symbol("ms"),
        series: &series,
        quantiles: &quantiles,
        counts: COUNTS,
    });

    assert_eq!(
        data.header,
        [
            "bucket_start",
            "bucket_end",
            "count",
            "min",
            "min_at",
            "min_source",
            "min_generation",
            "min_line",
            "min_value_start",
            "min_value_end",
            "max",
            "max_at",
            "max_source",
            "max_generation",
            "max_line",
            "max_value_start",
            "max_value_end",
            "sum",
            "mean",
            "quantile_0.5",
            "quantile_0.99",
            "lowest_quantiles_collapsed"
        ]
    );
    assert_eq!(
        data.column("bucket_start"),
        [at(0), at(1_000), at(2_000)].map(|t| t.to_string())
    );
    assert_eq!(
        data.column("bucket_end")[2],
        at(2_500).to_string(),
        "the last is shorter"
    );
    assert_eq!(data.column("count"), ["3", "0", "1"]);
    // Integers in full, floats in their shortest exact form, never a zero
    // for a bucket without samples.
    assert_eq!(data.column("min"), ["-5", "", "1e300"]);
    assert_eq!(data.column("max"), ["9007199254740993", "", "1e300"]);
    assert_eq!(data.column("min_line"), ["2", "", "4"]);
    assert_eq!(data.column("min_source"), ["4", "", "4"]);
    assert_eq!(data.column("min_generation"), ["2", "", "2"]);
    assert_eq!(data.column("min_value_start"), ["110", "", "310"]);
    assert_eq!(data.column("min_value_end"), ["112", "", "312"]);
    assert_eq!(data.column("max_at")[0], at(0).to_string());
    for (name, value) in [
        ("sum", series.buckets()[0].stats().sum()),
        ("mean", series.buckets()[0].stats().mean()),
        ("quantile_0.5", series.buckets()[0].quantile(quantiles[0])),
        ("quantile_0.99", series.buckets()[0].quantile(quantiles[1])),
    ] {
        let column = data.column(name);
        assert_eq!(column[0].parse().ok(), value, "{name}");
        assert_eq!(column[1], "", "{name}");
    }

    let about = about.pairs();
    for (key, value) in [
        ("format", "logsy-chart-data"),
        ("version", "1"),
        ("kind", "metric_series"),
        ("title", "Queue"),
        ("metric", "queue_depth"),
        ("unit", "ms"),
        ("range_start", "2026-03-01T09:15:00Z"),
        ("range_end", "2026-03-01T09:15:02.500Z"),
        ("buckets", "3"),
        ("bucket_width_seconds", "1"),
        ("quantile_method", "DDSketch"),
        ("quantile_relative_accuracy", "0.01"),
        // The first bucket spans 17 powers of ten, more than the sketch holds.
        ("buckets_with_collapsed_quantiles", "1"),
        ("samples_in_range", "4"),
        ("samples_outside_range", "1"),
        ("events_read", "100"),
        ("events_missing_value", "4"),
        ("events_invalid_value", "3"),
        ("events_missing_time", "2"),
        ("events_invalid_time", "1"),
        ("events_unplaced_time", "0"),
        ("events_truncated", "5"),
        ("source_4_path", r"C:\logs\app, main.log"),
        ("source_4_read", "complete"),
        ("rows", "3"),
        ("complete", "true"),
    ] {
        assert_eq!(about.get(key).copied(), Some(value), "{key}");
    }
}

#[test]
fn collapsed_quantiles_are_disclosed_per_bucket_and_in_total() {
    let limits = must(AggregationLimits::new(10, 0.01, 16));
    let mut aggregator = MetricAggregator::new(buckets(2_000, 1_000), &limits);
    for line in 1..=200 {
        let value = 1.1_f64.powi(line as i32);
        aggregator.add(&sample(0, MetricValue::Float(value), line));
    }
    aggregator.add(&sample(1_500, MetricValue::Float(1.0), 201));
    let series = aggregator.finish();
    let (data, about) = export(ChartData::MetricSeries {
        metric: "m",
        unit: None,
        series: &series,
        quantiles: &quantiles(),
        counts: COUNTS,
    });
    assert_eq!(data.column("lowest_quantiles_collapsed"), ["true", "false"]);
    let about = about.pairs();
    assert_eq!(about["buckets_with_collapsed_quantiles"], "1");
    assert_eq!(about["unit"], "", "no unit is empty, not a guess");
}

#[test]
fn a_sum_beyond_the_float_range_is_empty_beside_its_count() {
    let limits = AggregationLimits::default();
    let mut aggregator = MetricAggregator::new(buckets(1_000, 1_000), &limits);
    for line in 1..=2 {
        aggregator.add(&sample(0, MetricValue::Float(f64::MAX), line));
    }
    let series = aggregator.finish();
    let (data, _) = export(ChartData::MetricSeries {
        metric: "m",
        unit: None,
        series: &series,
        quantiles: &[],
        counts: COUNTS,
    });
    assert_eq!(data.column("count"), ["2"]);
    assert_eq!(data.column("sum"), [""]);
    assert_eq!(data.column("mean"), [""]);
    assert!(!data.header.iter().any(|name| name.starts_with("quantile_")));
}
