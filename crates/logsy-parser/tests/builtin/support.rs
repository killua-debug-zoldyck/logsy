//! Shared helpers: reading a fixture through a built-in profile and
//! comparing every record with what the fixture's format says it holds.

use std::fmt::Display;
use std::ops::ControlFlow;
use std::path::Path;

use logsy_index::LineStream;
use logsy_io::{EncodingChoice, PositionedReader, ReadLimits, detect_source_encoding};
use logsy_model::{CancellationToken, FileGeneration, SourceId};
use logsy_parser::{
    BuiltinProfile, CivilDateTime, FieldExtraction, FieldValue, GroupingOutcome, LogicalRecord,
    ParserProfile, ProfileLimits, Severity, SeverityExtraction, SourceTimeZone,
    TimestampExtraction, TimestampNormalizer, UtcOffset, UtcTimestamp, group_records,
};

/// Unwraps a setup step, naming it in the panic. Helpers are not `#[test]`
/// functions, so Clippy's test exemption for `unwrap` does not cover them.
pub fn must<T, E: Display>(result: Result<T, E>, step: &str) -> T {
    result.unwrap_or_else(|error| panic!("{step}: {error}"))
}

/// A built-in profile, loaded with the default limits.
pub fn load(builtin: BuiltinProfile) -> ParserProfile {
    must(
        builtin.load(&ProfileLimits::default()),
        &format!("load {builtin:?}"),
    )
}

/// The instant of a UTC date and time.
pub fn utc(date: (i32, u8, u8), time: (u8, u8, u8), nanos: u32) -> UtcTimestamp {
    let civil = must(
        CivilDateTime::new(Some(date.0), date.1, date.2, time.0, time.1, time.2, nanos),
        "civil date",
    );
    must(civil.to_utc(UtcOffset::UTC).ok_or("out of range"), "to UTC")
}

/// What a record's timestamp should be.
#[derive(Debug)]
pub enum Ts {
    /// Read, and placed at this instant (sources without a written offset
    /// are normalized as UTC).
    At(UtcTimestamp),
    /// No timestamp on the record's first line.
    Missing,
    /// A timestamp is there but does not fit the profile's format.
    Invalid,
}

/// What one record of a fixture should yield.
pub struct Expected {
    /// The record's first physical line (1-based) and its line count.
    pub lines: (u64, u64),
    pub timestamp: Ts,
    /// `None` when the record has no severity.
    pub severity: Option<Severity>,
    /// Field values; a field not listed must be missing.
    pub fields: Vec<(&'static str, FieldValue)>,
}

/// Groups the fixture `name` (in `tests/fixtures/builtin`) with the
/// built-in profile and checks every record against `expected`.
pub fn check_fixture(builtin: BuiltinProfile, name: &str, expected: &[Expected]) {
    let profile = load(builtin);
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/builtin")
        .join(name);
    let bytes = must(std::fs::read(&path), "read fixture");
    let records = group(&path, &profile);
    assert_eq!(records.len(), expected.len(), "{name}: record count");

    let utc_zone = must(SourceTimeZone::from_name("UTC"), "UTC zone");
    let zone = profile
        .timestamp()
        .and_then(|rule| rule.zone())
        .unwrap_or(&utc_zone);
    let mut normalizer = TimestampNormalizer::new(Some(zone), None);
    for (index, (record, want)) in records.iter().zip(expected).enumerate() {
        let event = record.event();
        let lines = event.lines();
        assert_eq!(
            (lines.first(), lines.count()),
            want.lines,
            "{name} record {index}: lines"
        );
        let span = event.span();
        let start = must(usize::try_from(span.start().get()), "span start");
        let end = must(usize::try_from(span.end().get()), "span end");
        let text = must(String::from_utf8(bytes[start..end].to_vec()), "UTF-8");
        let head = text.split('\n').next().unwrap_or_default();
        let head = head.strip_suffix('\r').unwrap_or(head);

        let timestamp = profile
            .timestamp()
            .map_or(TimestampExtraction::Missing, |rule| rule.extract(head));
        match (&want.timestamp, timestamp) {
            (Ts::At(instant), TimestampExtraction::Parsed(parsed)) => {
                let placed = must(normalizer.normalize(parsed), "normalize");
                assert_eq!(placed.instant(), *instant, "{name} record {index}: {head}");
            }
            (Ts::Missing, TimestampExtraction::Missing)
            | (Ts::Invalid, TimestampExtraction::Invalid { .. }) => {}
            (want, got) => panic!("{name} record {index}: want {want:?}, got {got:?}: {head}"),
        }

        let severity = match profile.severity().map(|rule| rule.extract(head)) {
            Some(SeverityExtraction::Parsed(level)) => Some(level),
            Some(SeverityExtraction::Missing) | None => None,
            Some(other) => panic!("{name} record {index}: severity {other:?}: {head}"),
        };
        assert_eq!(severity, want.severity, "{name} record {index}: {head}");

        for field in profile.fields() {
            let got = match field.extract(&text) {
                FieldExtraction::Value { value, .. } => Some(value),
                FieldExtraction::Missing => None,
                FieldExtraction::Invalid { reason, .. } => {
                    panic!("{name} record {index}: {} invalid: {reason}", field.name())
                }
            };
            let wanted = want
                .fields
                .iter()
                .find(|(field_name, _)| *field_name == field.name())
                .map(|(_, value)| value.clone());
            assert_eq!(got, wanted, "{name} record {index}: field {}", field.name());
        }
        for (field_name, _) in &want.fields {
            assert!(
                profile.field(field_name).is_some(),
                "{name}: the profile has no field {field_name}"
            );
        }
    }
}

fn group(path: &Path, profile: &ParserProfile) -> Vec<LogicalRecord> {
    let reader = must(PositionedReader::open(path, ReadLimits::default()), "open");
    let encoding = must(
        detect_source_encoding(&reader, EncodingChoice::Detect),
        "encoding",
    );
    let mut stream = must(
        LineStream::new(&reader, encoding, 4096, 64 * 1024),
        "stream",
    );
    let mut records = Vec::new();
    let outcome = must(
        group_records(
            &mut stream,
            encoding.encoding,
            profile,
            SourceId::from_raw(1),
            FileGeneration::FIRST,
            &CancellationToken::new(),
            |record| {
                records.push(record);
                ControlFlow::Continue(())
            },
        ),
        "group",
    );
    assert!(
        matches!(outcome, GroupingOutcome::Completed { .. }),
        "{outcome:?}"
    );
    records
}

/// A text field value.
pub fn text(value: &str) -> FieldValue {
    FieldValue::Text(value.to_owned())
}
