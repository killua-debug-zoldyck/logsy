//! Field values are extracted from a record's text, typed, and flagged when
//! missing or invalid.

use logsy_parser::{FieldExtraction, FieldValue};

use crate::support::{fixture_profile, profile};

const RECORD: &str = "2026-01-01 00:00:00.000 ERROR [worker-3] CorrelationId=00ff ProcessingTime=187ms Failed\nSystem.TimeoutException\n   at A.B()";

#[test]
fn string_and_integer_fields_are_typed() {
    let profile = fixture_profile("log-gen-text.toml");
    let field = |name: &str| profile.field(name).expect("field");

    assert_eq!(
        field("correlation_id").extract(RECORD),
        FieldExtraction::Value {
            value: FieldValue::Text("00ff".to_owned()),
            span: 55..59,
        }
    );
    assert_eq!(
        field("processing_time").extract(RECORD),
        FieldExtraction::Value {
            value: FieldValue::Integer(187),
            span: 75..78,
        }
    );
    assert!(profile.field("unknown").is_none());
}

#[test]
fn float_fields_parse_decimal_and_exponent_forms() {
    let profile = profile(
        "schema_version = 1\nname = \"f\"\n[[fields]]\nname = \"ratio\"\npattern = 'ratio=(?<ratio>\\S+)'\ntype = \"float\"\n",
    );
    let field = profile.field("ratio").expect("field");

    assert_eq!(
        field.extract("ratio=0.25"),
        FieldExtraction::Value {
            value: FieldValue::Float(0.25),
            span: 6..10
        }
    );
    assert_eq!(
        field.extract("ratio=-1.5e3"),
        FieldExtraction::Value {
            value: FieldValue::Float(-1500.0),
            span: 6..12
        }
    );
    assert!(matches!(
        field.extract("ratio=NaN"),
        FieldExtraction::Invalid { .. }
    ));
    assert!(matches!(
        field.extract("ratio=inf"),
        FieldExtraction::Invalid { .. }
    ));
    assert!(
        matches!(field.extract("ratio=abc"), FieldExtraction::Invalid { span, .. } if span == (6..9))
    );
}

#[test]
fn an_integer_that_does_not_fit_is_flagged_invalid() {
    let profile = fixture_profile("log-gen-text.toml");
    let text = "ProcessingTime=99999999999999999999ms";

    match profile
        .field("processing_time")
        .expect("field")
        .extract(text)
    {
        FieldExtraction::Invalid { span, reason } => {
            assert_eq!(&text[span], "99999999999999999999");
            assert!(reason.contains("integer"), "{reason}");
        }
        other => panic!("expected invalid, got {other:?}"),
    }
}

#[test]
fn a_field_absent_from_the_record_is_missing() {
    let profile = fixture_profile("log-gen-text.toml");

    assert_eq!(
        profile
            .field("correlation_id")
            .expect("field")
            .extract("no id here\nnor here"),
        FieldExtraction::Missing
    );
}

#[test]
fn patterns_run_line_by_line_and_the_first_line_with_a_match_wins() {
    let profile = profile(
        "schema_version = 1\nname = \"m\"\n[[fields]]\nname = \"code\"\npattern = 'code=(?<code>\\w+)\\s*$'\n",
    );
    let field = profile.field("code").expect("field");
    let text = "head\r\nfirst code=A1\r\nsecond code=B2";

    assert_eq!(
        field.extract(text),
        FieldExtraction::Value {
            value: FieldValue::Text("A1".to_owned()),
            span: 17..19
        }
    );
}

#[test]
fn values_display_as_written() {
    assert_eq!(FieldValue::Text("x".to_owned()).to_string(), "x");
    assert_eq!(FieldValue::Integer(-3).to_string(), "-3");
    assert_eq!(FieldValue::Float(0.5).to_string(), "0.5");
}

#[test]
fn crlf_terminators_are_not_part_of_values() {
    let profile = profile(
        "schema_version = 1\nname = \"c\"\n[[fields]]\nname = \"rest\"\npattern = 'rest=(?<rest>.+)$'\n",
    );
    let field = profile.field("rest").expect("field");

    assert_eq!(
        field.extract("rest=A1\r\nnext"),
        FieldExtraction::Value {
            value: FieldValue::Text("A1".to_owned()),
            span: 5..7
        }
    );
}
