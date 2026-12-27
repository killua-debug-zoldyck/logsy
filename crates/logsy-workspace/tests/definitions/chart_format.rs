use std::time::Duration;

use logsy_analytics::{
    AggregationLimits, MAX_BUCKET_WIDTH, MetricAggregator, MetricSample, MetricValue, TimeBuckets,
};
use logsy_model::{
    ByteOffset, ByteSpan, EventRef, FileGeneration, LineRange, Provenance, SourceId,
};
use logsy_parser::{ParsedTimestamp, TimestampNormalizer, UtcTimestamp};
use logsy_workspace::{ChartAggregation, ChartConfiguration};

use crate::support::{aggregation, capture_metric, configuration, field_metric, must, parse};

const CAPTURE_TEXT: &str = r#"schema_version = 1
name = "Queue depth per minute"

[metric]
name = "queue_depth"
pattern = "QueueDepth=(?<depth>\\d+)"
group = "depth"
type = "integer"
unit = "count"

[aggregation]
bucket_width_ms = 60000
max_buckets = 500
relative_accuracy = 0.01
max_sketch_bins = 2048
quantiles = [0.5, 0.95, 1.0]
"#;

#[test]
fn a_configuration_is_written_in_full() {
    let chart = configuration(capture_metric(), aggregation(0.01, &[0.5, 0.95, 1.0]));
    assert_eq!(chart.to_text(), CAPTURE_TEXT);
}

#[test]
fn what_a_field_metric_leaves_to_the_profile_stays_left_out() {
    let chart = configuration(field_metric(), aggregation(0.01, &[]));
    let text = chart.to_text();
    assert!(
        text.contains("[metric]\nname = \"latency\"\nfield = \"elapsed\"\n\n[aggregation]"),
        "{text}"
    );
    assert!(text.contains("quantiles = []\n"), "{text}");
    assert_eq!(must(parse(&text)), chart);
}

#[test]
fn the_restored_definition_is_identical() {
    // Floats that decimal notation cannot express exactly.
    for accuracy in [0.1 / 3.0, 0.0001, 0.1, 0.012_345_678_901_234_567] {
        let quantiles = [
            0.0,
            0.1 + 0.2,
            1.0 / 3.0,
            f64::MIN_POSITIVE,
            1.0 - f64::EPSILON,
        ];
        let original = configuration(capture_metric(), aggregation(accuracy, &quantiles));

        let restored = must(parse(&original.to_text()));

        assert_eq!(restored, original);
        let bits = |chart: &ChartConfiguration| {
            let aggregation = chart.aggregation();
            let mut bits = vec![aggregation.limits.relative_accuracy().to_bits()];
            bits.extend(aggregation.quantiles.iter().map(|q| q.value().to_bits()));
            bits
        };
        assert_eq!(bits(&restored), bits(&original));
    }
}

#[test]
fn every_width_the_engine_takes_in_milliseconds_survives() {
    for width in [Duration::from_millis(1), MAX_BUCKET_WIDTH] {
        let original = configuration(
            field_metric(),
            ChartAggregation {
                bucket_width: width,
                ..aggregation(0.01, &[0.5])
            },
        );
        assert_eq!(must(parse(&original.to_text())), original);
    }
}

#[test]
fn the_restored_configuration_gives_the_same_numbers() {
    let original = configuration(capture_metric(), aggregation(0.03, &[0.5, 0.9, 0.99]));
    let restored = must(parse(&original.to_text()));
    let numbers = results(&original);
    assert!(numbers.len() > 10);
    assert_eq!(results(&restored), numbers);
    // The settings matter: another accuracy gives other estimates.
    let other = configuration(capture_metric(), aggregation(0.01, &[0.5, 0.9, 0.99]));
    assert_ne!(results(&other), numbers);
}

/// Count and quantiles of each bucket over a fixed series, computed with the
/// settings of `chart`.
fn results(chart: &ChartConfiguration) -> Vec<(u64, Vec<Option<u64>>)> {
    let aggregation = chart.aggregation();
    let limits: &AggregationLimits = &aggregation.limits;
    let at = |seconds| must(UtcTimestamp::from_unix(1_772_323_200 + seconds, 0).ok_or("time"));
    let buckets = must(TimeBuckets::new(
        at(0),
        at(1_200),
        aggregation.bucket_width,
        limits,
    ));
    let mut aggregator = MetricAggregator::new(buckets, limits);
    let mut normalizer = TimestampNormalizer::new(None, None);
    for second in 0..1_200_u64 {
        let span = must(ByteSpan::new(
            ByteOffset::new(second * 10),
            ByteOffset::new(second * 10 + 9),
        ));
        aggregator.add(&MetricSample {
            event: EventRef::new(
                Provenance::new(SourceId::from_raw(1), FileGeneration::FIRST, span),
                must(LineRange::new(second + 1, 1)),
            ),
            timestamp: must(normalizer.normalize(ParsedTimestamp::Utc(at(second as i64)))),
            value: MetricValue::Integer((second * 7_919 % 10_007) as i64 + 1),
            value_span: span,
        });
    }
    let series = aggregator.finish();
    series
        .buckets()
        .iter()
        .map(|bucket| {
            let quantiles = aggregation.quantiles.iter();
            (
                bucket.stats().count(),
                quantiles
                    .map(|&q| bucket.quantile(q).map(f64::to_bits))
                    .collect(),
            )
        })
        .collect()
}
