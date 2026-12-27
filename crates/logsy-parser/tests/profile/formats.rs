//! The timestamp format language: what is accepted and what is rejected.

use logsy_parser::{FormatError, TimestampFormat};

#[test]
fn common_formats_are_accepted() {
    for format in [
        "%Y-%m-%d %H:%M:%S",
        "%Y-%m-%d %H:%M:%S.%f",
        "%Y-%m-%d %H:%M:%S,%f",
        "%Y-%m-%dT%H:%M:%S.%f%z",
        "%d/%b/%Y:%H:%M:%S %z",
        "%b %e %H:%M:%S",
        "%Y%m%d%H%M%S",
        "%Y-%m-%d %H:%M",
        "%s",
        "%s.%f",
        "100%% %Y-%m-%d %H:%M",
    ] {
        let parsed = TimestampFormat::parse(format);
        assert!(parsed.is_ok(), "{format}: {parsed:?}");
    }
}

#[test]
fn a_format_without_year_is_reported_as_such() {
    let syslog = TimestampFormat::parse("%b %e %H:%M:%S").expect("valid");
    let iso = TimestampFormat::parse("%Y-%m-%dT%H:%M:%S").expect("valid");
    let epoch = TimestampFormat::parse("%s").expect("valid");

    assert!(!syslog.has_year());
    assert!(iso.has_year());
    assert!(epoch.has_year());
}

#[test]
fn invalid_formats_are_rejected_with_the_reason() {
    let cases = [
        ("", FormatError::Empty),
        (
            "%Y-%m-%d %H:%M:%Q",
            FormatError::UnknownDirective { directive: 'Q' },
        ),
        ("%Y-%m-%d %H:%M:%S%", FormatError::DanglingPercent),
        (
            "%Y %Y-%m-%d %H:%M",
            FormatError::RepeatedDirective { directive: 'Y' },
        ),
        (
            "%m %b %d %H:%M",
            FormatError::RepeatedDirective { directive: 'b' },
        ),
        (
            "%Y-%m-%d",
            FormatError::MissingComponent {
                component: "hour (%H)",
            },
        ),
        (
            "%Y-%d %H:%M",
            FormatError::MissingComponent {
                component: "month (%m or %b)",
            },
        ),
        (
            "%Y-%m %H:%M",
            FormatError::MissingComponent {
                component: "day (%d or %e)",
            },
        ),
        (
            "%Y-%m-%d %H",
            FormatError::MissingComponent {
                component: "minute (%M)",
            },
        ),
        ("%Y-%m-%d %H:%M.%f", FormatError::FractionWithoutSeconds),
        ("%s %Y", FormatError::EpochWithCalendar),
        ("%s %z", FormatError::EpochWithCalendar),
    ];
    for (format, expected) in cases {
        assert_eq!(TimestampFormat::parse(format), Err(expected), "{format}");
    }
}

#[test]
fn format_errors_explain_the_directives() {
    let message = FormatError::UnknownDirective { directive: 'Q' }.to_string();

    assert!(message.contains("%Q"), "{message}");
    assert!(message.contains("%Y"), "{message}");
}
