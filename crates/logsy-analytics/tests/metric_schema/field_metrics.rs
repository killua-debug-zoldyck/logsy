//! Metrics read from a parser profile field take the field's type and unit,
//! and are checked against each profile they are used with.

use logsy_analytics::{MetricError, MetricSource};
use logsy_parser::{FieldType, Unit};

use crate::support::{define, field_spec, must, profile};

#[test]
fn a_field_metric_inherits_type_and_unit() {
    let metric = must(
        define(&field_spec("latency", "processing_time", None, None)),
        "define",
    );

    assert!(matches!(metric.source(), MetricSource::Field(name) if name == "processing_time"));
    let resolved = must(metric.resolve(&profile()), "resolve");
    assert_eq!(resolved.value_type(), FieldType::Integer);
    assert_eq!(resolved.unit(), Some(Unit::Milliseconds));
}

#[test]
fn a_field_metric_may_restate_the_fields_type_and_unit() {
    let metric = must(
        define(&field_spec(
            "latency",
            "processing_time",
            Some("integer"),
            Some("ms"),
        )),
        "define",
    );

    assert!(metric.resolve(&profile()).is_ok());
}

#[test]
fn a_field_metric_that_contradicts_its_field_is_rejected() {
    let profile = profile();
    let type_clash = must(
        define(&field_spec(
            "latency",
            "processing_time",
            Some("float"),
            None,
        )),
        "define",
    );
    assert_eq!(
        type_clash.resolve(&profile).err(),
        Some(MetricError::TypeMismatch {
            field: "processing_time".to_owned(),
            field_type: FieldType::Integer,
            metric_type: FieldType::Float,
        })
    );

    let unit_clash = must(
        define(&field_spec("latency", "processing_time", None, Some("s"))),
        "define",
    );
    let error = unit_clash.resolve(&profile).expect_err("rejected");
    assert_eq!(
        error,
        MetricError::UnitMismatch {
            field: "processing_time".to_owned(),
            field_unit: Some(Unit::Milliseconds),
            metric_unit: Unit::Seconds,
        }
    );
    assert!(error.to_string().contains("ms"), "{error}");
}

#[test]
fn the_field_must_exist_and_be_numeric() {
    let profile = profile();
    let unknown = must(
        define(&field_spec("m", "queue_depth", None, None)),
        "define",
    );
    assert_eq!(
        unknown.resolve(&profile).err(),
        Some(MetricError::UnknownField {
            name: "queue_depth".to_owned()
        })
    );

    let text = must(define(&field_spec("m", "user", None, None)), "define");
    assert_eq!(
        text.resolve(&profile).err(),
        Some(MetricError::FieldNotNumeric {
            name: "user".to_owned()
        })
    );
}

#[test]
fn a_field_reference_must_be_a_field_name() {
    assert_eq!(
        define(&field_spec("m", "Processing Time", None, None)).err(),
        Some(MetricError::InvalidName {
            name: "Processing Time".to_owned()
        })
    );
}

#[test]
fn a_float_field_without_unit_resolves_without_unit() {
    let metric = must(define(&field_spec("r", "ratio", None, None)), "define");

    let resolved = must(metric.resolve(&profile()), "resolve");

    assert_eq!(resolved.value_type(), FieldType::Float);
    assert_eq!(resolved.unit(), None);
}
