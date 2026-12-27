//! Extraction over synthetic `log-gen` output, checked against the
//! generator's ground truth.

use log_gen::{GeneratorConfig, write_file};
use logsy_parser::{
    ParsedTimestamp, SeverityExtraction, TimestampError, TimestampExtraction, UtcOffset,
    UtcTimestamp,
};

use crate::support::{TempPath, fixture_profile, must};

fn lines(config: &GeneratorConfig, name: &str) -> Vec<String> {
    let path = TempPath::new(name);
    must(write_file(config, path.path()), "generate");
    let bytes = must(std::fs::read(path.path()), "read fixture");
    String::from_utf8_lossy(&bytes)
        .lines()
        .map(str::to_owned)
        .collect()
}

#[test]
fn every_well_formed_record_yields_its_generated_time_and_level() {
    let config = GeneratorConfig {
        seed: 3,
        target_bytes: 64 * 1024,
        multiline_per_mille: 0,
        long_line_per_mille: 0,
        malformed_per_mille: 0,
        ..GeneratorConfig::default()
    };
    let profile = fixture_profile("log-gen-text.toml");
    let timestamp = profile.timestamp().expect("timestamp rule");
    let severity = profile.severity().expect("severity rule");

    let lines = lines(&config, "well-formed");
    assert!(lines.len() > 100, "{} lines", lines.len());
    for (index, line) in lines.iter().enumerate() {
        let expected_ms = config.start_unix_ms + index as u64 * u64::from(config.interval_ms);
        let expected = UtcTimestamp::from_unix(
            i64::try_from(expected_ms / 1000).expect("seconds fit"),
            u32::try_from(expected_ms % 1000).expect("ms fit") * 1_000_000,
        );
        match timestamp.extract(line) {
            TimestampExtraction::Parsed(ParsedTimestamp::Civil {
                datetime,
                offset: None,
            }) => {
                assert_eq!(
                    datetime.to_utc(UtcOffset::UTC),
                    expected,
                    "line {index}: {line}"
                );
            }
            other => panic!("line {index}: {other:?}"),
        }
        assert!(
            matches!(severity.extract(line), SeverityExtraction::Parsed(_)),
            "line {index}: {line}"
        );
    }
}

#[test]
fn malformed_records_and_stack_traces_are_flagged_not_dropped() {
    let config = GeneratorConfig {
        seed: 5,
        target_bytes: 64 * 1024,
        multiline_per_mille: 200,
        long_line_per_mille: 0,
        malformed_per_mille: 800,
        ..GeneratorConfig::default()
    };
    let timestamp = fixture_profile("log-gen-text.toml");
    let rule = timestamp.timestamp().expect("timestamp rule");

    let (mut parsed, mut missing, mut invalid) = (0, 0, 0);
    for line in lines(&config, "malformed") {
        match rule.extract(&line) {
            TimestampExtraction::Parsed(_) => parsed += 1,
            TimestampExtraction::Missing => missing += 1,
            TimestampExtraction::Invalid { span, error } => {
                assert_eq!(
                    error,
                    TimestampError::OutOfRange {
                        component: "month",
                        value: 13
                    },
                    "{line}"
                );
                assert_eq!(&line[span][4..8], "-13-", "{line}");
                invalid += 1;
            }
        }
    }
    // Records with invalid encoding or an embedded NUL keep a valid
    // timestamp; missing timestamps and stack-trace lines have none; month 13
    // is impossible.
    assert!(
        parsed > 0 && missing > 0 && invalid > 0,
        "{parsed} {missing} {invalid}"
    );
}
