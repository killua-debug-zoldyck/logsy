//! What cannot become a sample is counted, once per record, and never
//! turned into a zero.

use logsy_analytics::{MetricCounts, MetricSourceOutcome, MetricValue};
use logsy_io::ReadLimits;
use logsy_model::CancellationToken;
use logsy_parser::{SearchConfig, SourceTimeZone};

use crate::support::{
    Source, TempPath, capture_metric, extract, extract_with, field_metric, must, profile,
    timed_profile,
};

fn counts(
    outcome: &Result<MetricSourceOutcome, logsy_analytics::MetricSourceError>,
) -> MetricCounts {
    match outcome {
        Ok(MetricSourceOutcome::Extracted(counts)) => *counts,
        other => panic!("{other:?}"),
    }
}

#[test]
fn missing_and_malformed_values_are_counted_not_zero() {
    let text = "2026-03-01 09:15:00.000 INFO ProcessingTime=12ms\n\
                2026-03-01 09:15:01.000 INFO no value here\n\
                2026-03-01 09:15:02.000 INFO ProcessingTime=abcms\n\
                2026-03-01 09:15:03.000 INFO ProcessingTime=99999999999999999999ms\n\
                2026-03-01 09:15:04.000 INFO ProcessingTime=0ms\n";
    let path = TempPath::with_bytes("values", text.as_bytes());
    let profile = timed_profile();
    let (samples, reports) = extract(
        &[Source::new(path.path(), &profile)],
        &field_metric("processing_time"),
        &CancellationToken::new(),
        None,
    );
    let values: Vec<_> = samples.iter().map(|sample| sample.value).collect();
    assert_eq!(
        values,
        vec![MetricValue::Integer(12), MetricValue::Integer(0)]
    );
    assert_eq!(
        counts(&reports[0].result),
        MetricCounts {
            records: 5,
            samples: 2,
            missing_values: 1,
            invalid_values: 2,
            ..MetricCounts::default()
        }
    );
}

#[test]
fn non_finite_floats_are_malformed() {
    let text = "2026-03-01 09:15:00.000 INFO ratio=NaN\n\
                2026-03-01 09:15:01.000 INFO ratio=inf\n\
                2026-03-01 09:15:02.000 INFO ratio=0.5\n";
    let path = TempPath::with_bytes("floats", text.as_bytes());
    let profile = timed_profile();
    let (samples, reports) = extract(
        &[Source::new(path.path(), &profile)],
        &field_metric("ratio"),
        &CancellationToken::new(),
        None,
    );
    assert_eq!(samples.len(), 1);
    assert_eq!(counts(&reports[0].result).invalid_values, 2);
}

#[test]
fn values_without_a_usable_timestamp_are_counted_by_reason() {
    // A headless record (no timestamp), a malformed timestamp (month 13),
    // and one good record.
    let text = "orphan ProcessingTime=1ms\n\
                2026-13-01 09:15:00.000 INFO ProcessingTime=2ms\n\
                2026-03-01 09:15:00.000 INFO ProcessingTime=3ms\n";
    let path = TempPath::with_bytes("untimed", text.as_bytes());
    let profile = timed_profile();
    let (samples, reports) = extract(
        &[Source::new(path.path(), &profile)],
        &field_metric("processing_time"),
        &CancellationToken::new(),
        None,
    );
    assert_eq!(samples.len(), 1);
    assert_eq!(samples[0].value, MetricValue::Integer(3));
    assert_eq!(
        counts(&reports[0].result),
        MetricCounts {
            records: 3,
            samples: 1,
            missing_timestamps: 1,
            invalid_timestamps: 1,
            ..MetricCounts::default()
        }
    );
}

#[test]
fn a_record_without_value_is_counted_once_as_missing_value() {
    // No timestamp and no value: the value comes first.
    let text = "orphan without anything\n2026-03-01 09:15:00.000 INFO ProcessingTime=3ms\n";
    let path = TempPath::with_bytes("both", text.as_bytes());
    let profile = timed_profile();
    let (_, reports) = extract(
        &[Source::new(path.path(), &profile)],
        &field_metric("processing_time"),
        &CancellationToken::new(),
        None,
    );
    assert_eq!(
        counts(&reports[0].result),
        MetricCounts {
            records: 2,
            samples: 1,
            missing_values: 1,
            ..MetricCounts::default()
        }
    );
}

fn unzoned_profile() -> logsy_parser::ParserProfile {
    profile(
        "schema_version = 1\nname = \"unzoned\"\n\
         [timestamp]\npattern = '^(?<timestamp>\\S+ \\S+)'\nformat = \"%Y-%m-%d %H:%M:%S\"\n",
    )
}

#[test]
fn timestamps_without_zone_are_unplaced_until_the_caller_gives_one() {
    let text = "2026-07-01 12:00:00 v=1\n2026-07-01 12:00:01 v=2\n";
    let path = TempPath::with_bytes("zone", text.as_bytes());
    let profile = unzoned_profile();
    let metric = capture_metric(r"v=(?<v>\d+)", "v", "integer");

    let (samples, reports) = extract(
        &[Source::new(path.path(), &profile)],
        &metric,
        &CancellationToken::new(),
        None,
    );
    assert!(samples.is_empty());
    assert_eq!(
        counts(&reports[0].result),
        MetricCounts {
            records: 2,
            unplaced_timestamps: 2,
            ..MetricCounts::default()
        }
    );

    let paris = must(SourceTimeZone::from_name("Europe/Paris"), "zone");
    let mut source = Source::new(path.path(), &profile);
    source.zone = Some(&paris);
    let (samples, _) = extract(&[source], &metric, &CancellationToken::new(), None);
    // Paris is UTC+2 in July: 12:00 local is 10:00 UTC.
    let first = samples.first().expect("a sample").timestamp.instant();
    assert_eq!(first.unix_seconds() % 86_400, 10 * 3600);
}

#[test]
fn events_beyond_the_read_limit_are_counted_truncated() {
    let long_tail = "x".repeat(200);
    let text = format!(
        "2026-03-01 09:15:00.000 INFO ProcessingTime=5ms {long_tail}\n\
         2026-03-01 09:15:01.000 INFO {long_tail} ProcessingTime=6ms\n"
    );
    let path = TempPath::with_bytes("truncated", text.as_bytes());
    let profile = timed_profile();
    let mut source = Source::new(path.path(), &profile);
    source.read_limits = must(ReadLimits::new(128), "read limits");
    // Lines are read in chunks within the read limit.
    let config = must(SearchConfig::new(64, 1024), "search config");
    let (samples, reports) = extract_with(
        &[source],
        &field_metric("processing_time"),
        &config,
        &CancellationToken::new(),
        None,
    );
    assert_eq!(samples.len(), 1);
    assert_eq!(samples[0].value, MetricValue::Integer(5));
    assert_eq!(
        counts(&reports[0].result),
        MetricCounts {
            records: 2,
            samples: 1,
            missing_values: 1,
            truncated: 2,
            ..MetricCounts::default()
        }
    );
}
