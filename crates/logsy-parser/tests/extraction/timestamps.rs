//! Timestamps in common formats are parsed; invalid and missing ones are
//! flagged with the reason.

use logsy_parser::{
    CivilDateTime, ParsedTimestamp, TimestampError, TimestampExtraction, UtcOffset, UtcTimestamp,
};

use crate::support::{must, timestamp_rule};

fn read(format: &str, text: &str) -> TimestampExtraction {
    timestamp_rule(format).extract(text)
}

fn utc(seconds: i64, nanos: u32) -> ParsedTimestamp {
    ParsedTimestamp::Utc(must(
        UtcTimestamp::from_unix(seconds, nanos).ok_or("out of range"),
        "utc",
    ))
}

fn civil(year: Option<i32>, date: (u8, u8), time: (u8, u8, u8), nanos: u32) -> CivilDateTime {
    must(
        CivilDateTime::new(year, date.0, date.1, time.0, time.1, time.2, nanos),
        "civil date",
    )
}

fn parsed(extraction: TimestampExtraction) -> ParsedTimestamp {
    match extraction {
        TimestampExtraction::Parsed(timestamp) => timestamp,
        other => panic!("expected a parsed timestamp, got {other:?}"),
    }
}

/// 2026-12-17 10:00:00 UTC.
const DEC_17_10H: i64 = 1_797_501_600;

#[test]
fn iso_8601_with_utc_designator_and_offsets_is_a_utc_instant() {
    let format = "%Y-%m-%dT%H:%M:%S.%f%z";
    assert_eq!(
        parsed(read(format, "2026-12-17T10:00:00.123Z")),
        utc(DEC_17_10H, 123_000_000)
    );
    assert_eq!(
        parsed(read(format, "2026-12-17T11:00:00.5+01:00")),
        utc(DEC_17_10H, 500_000_000)
    );
    assert_eq!(
        parsed(read(format, "2026-12-17T04:30:00.000000001-05:30")),
        utc(DEC_17_10H, 1)
    );
    assert_eq!(
        parsed(read("%Y-%m-%dT%H:%M:%S%z", "2026-12-17T11:00:00+0100")),
        utc(DEC_17_10H, 0)
    );
    assert_eq!(
        parsed(read("%Y-%m-%dT%H:%M:%S%z", "2026-12-17T11:00:00+01")),
        utc(DEC_17_10H, 0)
    );
}

#[test]
fn access_log_and_serilog_timestamps_carry_their_offset() {
    assert_eq!(
        parsed(read("%d/%b/%Y:%H:%M:%S %z", "17/Dec/2026:11:00:00 +0100")),
        utc(DEC_17_10H, 0)
    );
    assert_eq!(
        parsed(read("%d/%b/%Y:%H:%M:%S %z", "17/dec/2026:10:00:00 Z")),
        utc(DEC_17_10H, 0)
    );
    assert_eq!(
        parsed(read(
            "%Y-%m-%d %H:%M:%S.%f %z",
            "2026-12-17 12:00:00.250 +02:00"
        )),
        utc(DEC_17_10H, 250_000_000)
    );
}

#[test]
fn timestamps_without_offset_are_civil_times_for_normalization() {
    assert_eq!(
        parsed(read("%Y-%m-%d %H:%M:%S,%f", "2026-12-17 10:00:00,123")),
        ParsedTimestamp::Civil {
            datetime: civil(Some(2026), (12, 17), (10, 0, 0), 123_000_000),
            offset: None,
        }
    );
    assert_eq!(
        parsed(read("%Y%m%d%H%M%S", "20261217100000")),
        ParsedTimestamp::Civil {
            datetime: civil(Some(2026), (12, 17), (10, 0, 0), 0),
            offset: None,
        }
    );
    assert_eq!(
        parsed(read("%Y-%m-%d %H:%M", "2026-12-17 10:07")),
        ParsedTimestamp::Civil {
            datetime: civil(Some(2026), (12, 17), (10, 7, 0), 0),
            offset: None,
        }
    );
}

#[test]
fn syslog_timestamps_have_no_year() {
    let format = "%b %e %H:%M:%S";
    assert_eq!(
        parsed(read(format, "Dec  7 10:00:00")),
        ParsedTimestamp::Civil {
            datetime: civil(None, (12, 7), (10, 0, 0), 0),
            offset: None,
        }
    );
    assert_eq!(
        parsed(read(format, "Feb 29 23:59:59")),
        ParsedTimestamp::Civil {
            datetime: civil(None, (2, 29), (23, 59, 59), 0),
            offset: None,
        }
    );
    let with_offset = parsed(read("%b %e %H:%M:%S %z", "Dec 17 10:00:00 +01:00"));
    assert_eq!(
        with_offset,
        ParsedTimestamp::Civil {
            datetime: civil(None, (12, 17), (10, 0, 0), 0),
            offset: UtcOffset::from_seconds(3600),
        }
    );
}

#[test]
fn unix_seconds_are_utc_instants() {
    assert_eq!(parsed(read("%s", "1797501600")), utc(DEC_17_10H, 0));
    assert_eq!(
        parsed(read("%s.%f", "1797501600.5")),
        utc(DEC_17_10H, 500_000_000)
    );
    assert_eq!(parsed(read("%s", "0")), utc(0, 0));
}

#[test]
fn civil_times_convert_to_utc_with_an_offset() {
    let datetime = civil(Some(2024), (2, 29), (0, 0, 0), 7);
    let plus_one = must(UtcOffset::from_seconds(3600).ok_or("offset"), "offset");

    assert_eq!(
        datetime.to_utc(UtcOffset::UTC),
        UtcTimestamp::from_unix(1_709_164_800, 7)
    );
    assert_eq!(
        datetime.to_utc(plus_one),
        UtcTimestamp::from_unix(1_709_161_200, 7)
    );
    assert_eq!(
        civil(None, (2, 29), (0, 0, 0), 0).to_utc(UtcOffset::UTC),
        None
    );
    assert_eq!(
        civil(Some(1969), (12, 31), (23, 59, 59), 0).to_utc(UtcOffset::UTC),
        UtcTimestamp::from_unix(-1, 0)
    );
}

#[test]
fn impossible_values_are_flagged_invalid_with_the_reason() {
    let format = "%Y-%m-%d %H:%M:%S";
    let cases = [
        (
            "2026-13-01 00:00:00",
            TimestampError::OutOfRange {
                component: "month",
                value: 13,
            },
        ),
        (
            "2026-00-01 00:00:00",
            TimestampError::OutOfRange {
                component: "month",
                value: 0,
            },
        ),
        (
            "2026-12-17 24:00:00",
            TimestampError::OutOfRange {
                component: "hour",
                value: 24,
            },
        ),
        (
            "2026-12-17 10:60:00",
            TimestampError::OutOfRange {
                component: "minute",
                value: 60,
            },
        ),
        (
            "2026-12-17 10:00:60",
            TimestampError::OutOfRange {
                component: "second",
                value: 60,
            },
        ),
        (
            "2026-02-29 00:00:00",
            TimestampError::ImpossibleDate {
                year: Some(2026),
                month: 2,
                day: 29,
            },
        ),
        (
            "2026-04-31 00:00:00",
            TimestampError::ImpossibleDate {
                year: Some(2026),
                month: 4,
                day: 31,
            },
        ),
    ];
    for (text, expected) in cases {
        match read(format, text) {
            TimestampExtraction::Invalid { span, error } => {
                assert_eq!(error, expected, "{text}");
                assert_eq!(span, 0..text.len(), "{text}");
            }
            other => panic!("{text}: expected invalid, got {other:?}"),
        }
    }
    assert!(matches!(
        read("%b %e %H:%M:%S", "Feb 30 00:00:00"),
        TimestampExtraction::Invalid {
            error: TimestampError::ImpossibleDate {
                year: None,
                month: 2,
                day: 30
            },
            ..
        }
    ));
    assert!(matches!(
        read("%Y-%m-%dT%H:%M:%S%z", "2026-12-17T10:00:00+24:00"),
        TimestampExtraction::Invalid {
            error: TimestampError::OutOfRange {
                component: "offset hours",
                value: 24
            },
            ..
        }
    ));
}

#[test]
fn text_that_does_not_follow_the_format_is_flagged_with_its_position() {
    let format = "%Y-%m-%d %H:%M:%S";
    let cases = [
        (
            "2026/12/17 10:00:00",
            TimestampError::LiteralMismatch {
                position: 4,
                expected: '-',
            },
        ),
        (
            "2026-1-17 10:00:00",
            TimestampError::Mismatch {
                position: 5,
                expected: "2-digit month",
            },
        ),
        (
            "26-12-17 10:00:00",
            TimestampError::Mismatch {
                position: 0,
                expected: "4-digit year",
            },
        ),
        (
            "2026-12-17 10:00",
            TimestampError::LiteralMismatch {
                position: 16,
                expected: ':',
            },
        ),
    ];
    for (text, expected) in cases {
        match read(format, text) {
            TimestampExtraction::Invalid { error, .. } => assert_eq!(error, expected, "{text}"),
            other => panic!("{text}: expected a mismatch, got {other:?}"),
        }
    }
    assert!(matches!(
        read(format, "2026-12-17 10:00:00 extra"),
        TimestampExtraction::Invalid {
            error: TimestampError::TrailingText { position: 19 },
            ..
        }
    ));
    assert!(matches!(
        read("%d/%b/%Y:%H:%M:%S %z", "17/Dez/2026:10:00:00 +0100"),
        TimestampExtraction::Invalid {
            error: TimestampError::Mismatch {
                position: 3,
                expected: "English month abbreviation"
            },
            ..
        }
    ));
    assert!(matches!(
        read("%s.%f", "1797501600.1234567890"),
        TimestampExtraction::Invalid {
            error: TimestampError::TrailingText { position: 20 },
            ..
        }
    ));
    assert!(matches!(
        read("%s", "99999999999999999999"),
        TimestampExtraction::Invalid {
            error: TimestampError::OutOfRange {
                component: "Unix seconds",
                ..
            },
            ..
        }
    ));
}

#[test]
fn a_line_without_a_timestamp_is_flagged_missing() {
    let rule = timestamp_rule("%Y-%m-%d %H:%M:%S");

    assert_eq!(rule.extract(""), TimestampExtraction::Missing);
}

#[test]
fn the_invalid_span_is_where_the_capture_is_in_the_line() {
    let text = "schema_version = 1\nname = \"t\"\n[timestamp]\npattern = '\\[(?<timestamp>[^\\]]+)\\]'\nformat = '%Y-%m-%d %H:%M:%S'\n";
    let profile = crate::support::profile(text);
    let rule = profile.timestamp().expect("timestamp rule");

    let line = "x [2026-13-01 00:00:00] y";
    match rule.extract(line) {
        TimestampExtraction::Invalid { span, .. } => assert_eq!(&line[span], "2026-13-01 00:00:00"),
        other => panic!("expected invalid, got {other:?}"),
    }
    assert_eq!(rule.extract("no brackets"), TimestampExtraction::Missing);
}

#[test]
fn timestamp_errors_explain_themselves() {
    let message = TimestampError::LiteralMismatch {
        position: 4,
        expected: '-',
    }
    .to_string();
    assert!(message.contains('5'), "{message}");
    let message = TimestampError::ImpossibleDate {
        year: Some(2026),
        month: 2,
        day: 29,
    }
    .to_string();
    assert!(message.contains("2026-02-29"), "{message}");
}
