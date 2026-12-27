//! Metrics read from their own named capture: name, pattern, numeric type
//! and unit are validated.

use logsy_analytics::{MetricError, MetricSource};
use logsy_parser::{CaptureError, FieldType, PatternError, RegexLimits, Unit};

use crate::support::{capture_spec, define, must, profile};

#[test]
fn the_queue_depth_example_is_a_valid_metric() {
    let spec = capture_spec(
        "queue_depth",
        r"QueueDepth=(?<depth>\d+)",
        "depth",
        Some("integer"),
        Some("count"),
    );

    let metric = must(define(&spec), "define");

    assert_eq!(metric.name(), "queue_depth");
    match metric.source() {
        MetricSource::Capture(pattern) => {
            assert_eq!(pattern.group(), "depth");
            let line = "2026-12-14 14:02:00 QueueDepth=280 ProcessingTime=56ms";
            assert_eq!(pattern.capture(line).map(|range| &line[range]), Some("280"));
        }
        other => panic!("expected a capture, got {other:?}"),
    }
    let resolved = must(metric.resolve(&profile()), "resolve");
    assert_eq!(resolved.value_type(), FieldType::Integer);
    assert_eq!(resolved.unit(), Some(Unit::Count));
}

#[test]
fn float_metrics_and_metrics_without_unit_are_valid() {
    let spec = capture_spec(
        "load",
        r"load=(?<load>[0-9.]+)",
        "load",
        Some("float"),
        None,
    );

    let resolved = must(must(define(&spec), "define").resolve(&profile()), "resolve");

    assert_eq!(resolved.value_type(), FieldType::Float);
    assert_eq!(resolved.unit(), None);
}

#[test]
fn names_must_be_identifiers() {
    for name in ["", "Queue", "9lives", "queue-depth", &"a".repeat(65)] {
        let spec = capture_spec(name, r"(?<v>\d+)", "v", Some("integer"), None);
        assert_eq!(
            define(&spec).err(),
            Some(MetricError::InvalidName {
                name: name.to_owned()
            }),
            "{name:?}"
        );
    }
}

#[test]
fn a_capture_metric_needs_a_numeric_type() {
    let missing = capture_spec("m", r"(?<v>\d+)", "v", None, None);
    assert_eq!(define(&missing).err(), Some(MetricError::MissingType));

    let text = capture_spec("m", r"(?<v>\d+)", "v", Some("string"), None);
    assert_eq!(define(&text).err(), Some(MetricError::NonNumericType));

    let unknown = capture_spec("m", r"(?<v>\d+)", "v", Some("decimal"), None);
    let error = define(&unknown).expect_err("rejected");
    assert_eq!(
        error,
        MetricError::UnknownType {
            value: "decimal".to_owned()
        }
    );
    assert!(error.to_string().contains("integer, float"), "{error}");
}

#[test]
fn units_come_from_the_catalogue() {
    let spec = capture_spec("m", r"(?<v>\d+)", "v", Some("integer"), Some("parsecs"));

    let error = define(&spec).expect_err("rejected");

    assert_eq!(
        error,
        MetricError::UnknownUnit {
            value: "parsecs".to_owned()
        }
    );
    assert!(error.to_string().contains("ms"), "{error}");
}

#[test]
fn patterns_are_compiled_within_limits_and_need_their_group() {
    let missing_group = capture_spec("m", r"(?<other>\d+)", "v", Some("integer"), None);
    let error = define(&missing_group).expect_err("rejected");
    assert_eq!(
        error,
        MetricError::Capture(CaptureError::MissingCapture {
            group: "v".to_owned()
        })
    );
    assert!(error.to_string().contains("(?<v>"), "{error}");

    let invalid = capture_spec("m", r"(?<v>\d+", "v", Some("integer"), None);
    assert!(matches!(
        define(&invalid).err(),
        Some(MetricError::Capture(CaptureError::Pattern(
            PatternError::InvalidRegex { .. }
        )))
    ));

    let line_break = capture_spec("m", r"(?<v>\d+)\n", "v", Some("integer"), None);
    assert_eq!(
        define(&line_break).err(),
        Some(MetricError::Capture(CaptureError::Pattern(
            PatternError::ContainsLineTerminator
        )))
    );

    let small = must(RegexLimits::new(1024, 1024), "limits");
    let big = capture_spec("m", r"(?<v>\w{60})", "v", Some("integer"), None);
    assert_eq!(
        logsy_analytics::MetricDefinition::new(&big, &small).err(),
        Some(MetricError::Capture(CaptureError::Pattern(
            PatternError::RegexTooBig { limit: 1024 }
        )))
    );
}
