use logsy_model::CancellationToken;
use logsy_parser::{
    FieldValue, NormalizationError, PreviewInput, PreviewLimit, PreviewOutcome, PreviewRange,
    Previewed, PreviewedTimestampError, ProfileLimits, SearchConfig, Severity, SourceTimeZone,
    TimestampError, preview_profile,
};

use crate::support::{Log, PROFILE, must};

#[test]
fn every_value_comes_with_its_source_bytes() {
    let log = Log::new(b"100 WARN took=12 user=ann\n  at x\n101 INFO took=7\n");
    let preview = log.preview_with(PROFILE);
    assert_eq!(preview.name, "preview");
    assert!(preview.complete);
    let [first, second] = preview.records.as_slice() else {
        panic!("{:?}", preview.records);
    };
    assert_eq!(first.event.lines().count(), 2);
    assert!(!first.headless && !first.truncated);

    let Previewed::Value { value, span } = &first.timestamp else {
        panic!("{:?}", first.timestamp);
    };
    assert_eq!(value.instant().unix_seconds(), 100);
    assert_eq!(log.text(*span), "100");
    let Previewed::Value { value, span } = &first.severity else {
        panic!("{:?}", first.severity);
    };
    assert_eq!(
        (*value, log.text(*span).as_str()),
        (Severity::Warning, "WARN")
    );
    let Previewed::Value { value, span } = &first.fields[0] else {
        panic!("{:?}", first.fields);
    };
    assert_eq!(value.value, FieldValue::Integer(12));
    assert_eq!(log.text(*span), "12");
    let Previewed::Value { value, span } = &first.fields[1] else {
        panic!("{:?}", first.fields);
    };
    assert_eq!(value.value, FieldValue::Text("ann".to_owned()));
    assert!(!value.cut);
    assert_eq!(log.text(*span), "ann");

    assert!(matches!(second.fields[1], Previewed::Missing));
}

#[test]
fn every_error_is_exact_and_located() {
    let log = Log::new(b"x9 LOUD took=fast\n");
    let preview = log.preview_with(PROFILE);
    let record = &preview.records[0];
    let Previewed::Invalid { span, error } = &record.timestamp else {
        panic!("{:?}", record.timestamp);
    };
    assert_eq!(log.text(*span), "x9");
    assert!(
        matches!(
            error,
            PreviewedTimestampError::Invalid(TimestampError::Mismatch { .. })
        ),
        "{error:?}"
    );
    let Previewed::Invalid { span, error } = &record.severity else {
        panic!("{:?}", record.severity);
    };
    assert_eq!(log.text(*span), "LOUD");
    assert!(error.contains("level"), "{error}");
    let Previewed::Invalid { span, error } = &record.fields[0] else {
        panic!("{:?}", record.fields);
    };
    assert_eq!(log.text(*span), "fast");
    assert!(error.contains("integer"), "{error}");
}

#[test]
fn a_time_that_cannot_be_placed_says_why() {
    let profile = "schema_version = 1\nname = \"local\"\n[timestamp]\n\
                   pattern = '^(?<timestamp>\\S+ \\S+)'\nformat = \"%Y-%m-%d %H:%M:%S\"\n";
    let log = Log::new(b"2026-03-01 09:15:00 no zone\n");
    let preview = log.preview_with(profile);
    let Previewed::Invalid { span, error } = &preview.records[0].timestamp else {
        panic!("{:?}", preview.records);
    };
    assert_eq!(log.text(*span), "2026-03-01 09:15:00");
    assert!(matches!(
        error,
        PreviewedTimestampError::Unplaced(NormalizationError::NoTimeZone)
    ));
    assert!(error.to_string().contains("time zone"), "{error}");
}

#[test]
fn the_users_zone_and_year_place_a_time_as_in_a_real_run() {
    let profile = "schema_version = 1\nname = \"short\"\n[timestamp]\n\
                   pattern = '^(?<timestamp>\\S+ \\S+)'\nformat = \"%m-%d %H:%M\"\n\
                   timezone = \"UTC\"\n";
    let log = Log::new(b"01-01 02:00 a\n");
    let zone = must(SourceTimeZone::from_name("+02:00"));
    let input = PreviewInput {
        zone: Some(&zone),
        reference_year: Some(1970),
        ..log.input()
    };
    let outcome = preview_profile(
        profile,
        &ProfileLimits::default(),
        &input,
        PreviewRange::Start,
        PreviewLimit::default(),
        &SearchConfig::default(),
        &CancellationToken::new(),
    );
    let PreviewOutcome::Previewed(preview) = must(outcome) else {
        panic!("nothing cancelled it");
    };
    let time = preview.records[0].timestamp.value();
    assert_eq!(time.map(|time| time.instant().unix_seconds()), Some(0));
}

#[test]
fn what_the_profile_does_not_define_is_not_an_error() {
    let log = Log::new(b"100 WARN took=12\n");
    let preview = log.preview_with("schema_version = 1\nname = \"plain\"\n");
    let record = &preview.records[0];
    assert!(matches!(record.timestamp, Previewed::NotDefined));
    assert!(matches!(record.severity, Previewed::NotDefined));
    assert!(record.fields.is_empty());
}

#[test]
fn spans_are_source_bytes_in_utf16() {
    let mut bytes = b"\xFF\xFE".to_vec();
    let text = "100 INFO é user=žofie\r\n";
    bytes.extend(text.encode_utf16().flat_map(u16::to_le_bytes));
    let log = Log::new(&bytes);
    let preview = log.preview_with(PROFILE);
    let Previewed::Value { span, .. } = &preview.records[0].fields[1] else {
        panic!("{:?}", preview.records);
    };
    assert_eq!(log.text(*span), "žofie");
    assert_eq!(span.len(), 10);
}

#[test]
fn a_long_text_value_is_cut_and_says_so() {
    let long = "é".repeat(2_000);
    let log = Log::new(format!("100 INFO user={long}\n").as_bytes());
    let preview = log.preview_with(PROFILE);
    let Previewed::Value { value, span } = &preview.records[0].fields[1] else {
        panic!("{:?}", preview.records);
    };
    assert!(value.cut);
    let FieldValue::Text(text) = &value.value else {
        panic!("{:?}", value.value);
    };
    assert!(text.len() <= logsy_parser::MAX_PREVIEW_TEXT_LEN);
    assert!(long.starts_with(text.as_str()) && text.len() > 1_000);
    // The span is of the whole value.
    assert_eq!(span.len(), 4_000);
}

#[test]
fn lines_before_the_first_record_are_marked_headless() {
    let log = Log::new(b"  at old\n100 INFO a\n");
    let preview = log.preview_with(PROFILE);
    let headless: Vec<_> = preview.records.iter().map(|one| one.headless).collect();
    assert_eq!(headless, [true, false]);
    assert!(matches!(preview.records[0].timestamp, Previewed::Missing));
}
