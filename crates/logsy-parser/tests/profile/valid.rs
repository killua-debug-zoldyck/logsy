//! Valid profiles, including the synthetic sample fixtures.

use logsy_parser::{FieldType, PROFILE_SCHEMA_VERSION, RecordBoundary, Unit};

use crate::support::{fixture, valid, with_header};

#[test]
fn the_schema_version_is_one() {
    assert_eq!(PROFILE_SCHEMA_VERSION, 1);
}

#[test]
fn the_log_gen_sample_profile_loads_every_section() {
    let profile = valid(&fixture("log-gen-text.toml"));

    assert_eq!(profile.name(), "log-gen generic timestamped text");
    let timestamp = profile.timestamp().expect("timestamp rule");
    assert_eq!(timestamp.format().as_str(), "%Y-%m-%d %H:%M:%S.%f");
    assert!(timestamp.format().has_year());
    assert_eq!(timestamp.timezone(), Some("UTC"));
    assert!(profile.severity().is_some());
    assert_eq!(profile.record_boundary(), RecordBoundary::TimestampBoundary);

    let fields: Vec<_> = profile
        .fields()
        .iter()
        .map(|field| (field.name(), field.value_type(), field.unit()))
        .collect();
    assert_eq!(
        fields,
        [
            ("thread", FieldType::String, None),
            ("correlation_id", FieldType::String, None),
            (
                "processing_time",
                FieldType::Integer,
                Some(Unit::Milliseconds)
            ),
        ]
    );
}

#[test]
fn the_minimal_sample_profile_has_defaults() {
    let profile = valid(&fixture("minimal.toml"));

    assert_eq!(profile.name(), "Plain text");
    assert!(profile.timestamp().is_none());
    assert!(profile.severity().is_none());
    assert!(profile.fields().is_empty());
    assert_eq!(profile.record_boundary(), RecordBoundary::EveryLine);
}

#[test]
fn the_access_log_sample_profile_has_numeric_fields_with_units() {
    let profile = valid(&fixture("web-access.toml"));

    let timestamp = profile.timestamp().expect("timestamp rule");
    assert_eq!(timestamp.timezone(), None);
    let units: Vec<_> = profile
        .fields()
        .iter()
        .map(|field| (field.name(), field.value_type(), field.unit()))
        .collect();
    assert_eq!(
        units,
        [
            ("status", FieldType::Integer, None),
            ("response_bytes", FieldType::Integer, Some(Unit::Bytes)),
            ("duration", FieldType::Float, Some(Unit::Seconds)),
        ]
    );
}

#[test]
fn named_captures_locate_their_group_in_the_text() {
    let profile = valid(&fixture("log-gen-text.toml"));
    let line =
        "2026-01-01 00:00:00.000 WARN  [worker-2] CorrelationId=9c3f ProcessingTime=187ms Done";

    let timestamp = profile.timestamp().expect("timestamp rule").pattern();
    assert_eq!(timestamp.group(), "timestamp");
    assert_eq!(
        timestamp.capture(line).map(|range| &line[range]),
        Some("2026-01-01 00:00:00.000")
    );
    let severity = profile.severity().expect("severity rule").pattern();
    assert_eq!(
        severity.capture(line).map(|range| &line[range]),
        Some("WARN")
    );
    let duration = profile.fields()[2].pattern();
    assert_eq!(
        duration.capture(line).map(|range| &line[range]),
        Some("187")
    );
    assert_eq!(duration.capture("no match here"), None);
}

#[test]
fn a_field_without_type_is_text_without_unit() {
    let profile = valid(&with_header(
        "[[fields]]\nname = \"user\"\npattern = 'user=(?<user>\\w+)'\n",
    ));

    let field = &profile.fields()[0];
    assert_eq!(field.value_type(), FieldType::String);
    assert_eq!(field.unit(), None);
}

#[test]
fn every_unit_symbol_round_trips() {
    for unit in Unit::ALL {
        assert_eq!(Unit::from_symbol(unit.symbol()), Some(unit));
    }
    assert_eq!(Unit::from_symbol("parsecs"), None);
}

#[test]
fn a_profile_may_be_written_with_inline_tables_and_comments() {
    let profile = valid(&with_header(
        "# comment\ntimestamp = { pattern = '^(?<timestamp>\\S+)', format = '%s' }\n",
    ));

    assert_eq!(
        profile.timestamp().expect("timestamp").format().as_str(),
        "%s"
    );
}
