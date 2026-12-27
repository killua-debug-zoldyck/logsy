//! One test per built-in profile: its synthetic fixture holds every variant
//! `docs/how-it-works/parser-profiles.html` documents as supported, plus the documented
//! limitations, which must be flagged (missing or invalid), never misread.

use logsy_parser::FieldValue::Integer;
use logsy_parser::{BuiltinProfile, Severity};

use crate::support::{Expected, Ts, check_fixture, text, utc};

fn at(time: (u8, u8, u8), nanos: u32) -> Ts {
    Ts::At(utc((2026, 3, 1), time, nanos))
}

fn record(
    lines: (u64, u64),
    timestamp: Ts,
    severity: Option<Severity>,
    fields: Vec<(&'static str, logsy_parser::FieldValue)>,
) -> Expected {
    Expected {
        lines,
        timestamp,
        severity,
        fields,
    }
}

#[test]
fn generic_text_reads_any_fraction_and_keeps_stack_traces() {
    check_fixture(
        BuiltinProfile::GenericText,
        "generic-text.log",
        &[
            record(
                (1, 1),
                at((9, 15, 0), 123_000_000),
                Some(Severity::Info),
                vec![],
            ),
            record(
                (2, 1),
                at((9, 15, 1), 500_000_000),
                Some(Severity::Warning),
                vec![],
            ),
            // Lower-case level, nanosecond fraction, two continuation lines.
            record((3, 3), at((9, 15, 2), 1), Some(Severity::Error), vec![]),
            record(
                (6, 1),
                at((9, 15, 3), 250_000_000),
                Some(Severity::Trace),
                vec![],
            ),
            // 30 February is flagged, and still starts a record.
            record((7, 1), Ts::Invalid, Some(Severity::Info), vec![]),
        ],
    );
}

#[test]
fn generic_text_reads_a_level_in_square_brackets_as_well() {
    check_fixture(
        BuiltinProfile::GenericText,
        "generic-text-brackets.log",
        &[
            record(
                (1, 1),
                at((9, 15, 0), 123_000_000),
                Some(Severity::Info),
                vec![],
            ),
            // The owner's level word, in brackets.
            record((2, 1), at((9, 15, 1), 0), Some(Severity::Info), vec![]),
            record(
                (3, 2),
                at((9, 15, 2), 500_000_000),
                Some(Severity::Warning),
                vec![],
            ),
            record((5, 1), at((9, 15, 3), 0), Some(Severity::Error), vec![]),
            // A bare word is read as before.
            record((6, 1), at((9, 15, 4), 0), Some(Severity::Debug), vec![]),
        ],
    );
}

#[test]
fn generic_text_utc_reads_a_trailing_z_and_flags_a_time_without_one() {
    check_fixture(
        BuiltinProfile::GenericTextUtc,
        "generic-text-utc.log",
        &[
            record(
                (1, 1),
                at((9, 15, 0), 123_000_000),
                Some(Severity::Info),
                vec![],
            ),
            record(
                (2, 1),
                at((9, 15, 1), 500_000_000),
                Some(Severity::Warning),
                vec![],
            ),
            // Bracketed lower-case level, nanosecond fraction, a stack trace.
            record((3, 3), at((9, 15, 2), 1), Some(Severity::Error), vec![]),
            // 30 February is flagged, and still starts a record.
            record((6, 1), Ts::Invalid, Some(Severity::Info), vec![]),
            // Without the `Z` the time is not taken for UTC.
            record((7, 1), Ts::Invalid, Some(Severity::Info), vec![]),
            // Limitation: the fraction is required.
            record((8, 1), Ts::Invalid, Some(Severity::Info), vec![]),
            record((9, 1), at((9, 15, 6), 0), Some(Severity::Debug), vec![]),
        ],
    );
}

#[test]
fn generic_iso8601_reads_z_and_both_offset_spellings() {
    check_fixture(
        BuiltinProfile::GenericIso8601,
        "generic-iso8601.log",
        &[
            record(
                (1, 1),
                at((9, 15, 0), 123_000_000),
                Some(Severity::Info),
                vec![],
            ),
            record(
                (2, 1),
                at((9, 15, 1), 456_000_000),
                Some(Severity::Warning),
                vec![],
            ),
            record(
                (3, 2),
                at((9, 15, 2), 789_000_000),
                Some(Severity::Error),
                vec![],
            ),
            // Limitation: the fraction is required.
            record((5, 1), Ts::Invalid, Some(Severity::Info), vec![]),
        ],
    );
}

#[test]
fn json_lines_reads_common_key_spellings() {
    check_fixture(
        BuiltinProfile::JsonLines,
        "json-lines.log",
        &[
            record(
                (1, 1),
                at((9, 15, 0), 123_000_000),
                Some(Severity::Info),
                vec![("message", text("Service started"))],
            ),
            record(
                (2, 1),
                at((9, 15, 1), 500_000_000),
                Some(Severity::Warning),
                vec![("message", text("Disk usage at 91%"))],
            ),
            // Limitation: JSON escapes are kept as written, not decoded.
            record(
                (3, 1),
                at((9, 15, 2), 0),
                Some(Severity::Error),
                vec![("message", text(r#"Request \"orders\" failed"#))],
            ),
            // Serilog compact JSON (CLEF): `@t`, `@l`, `@mt`.
            record(
                (4, 1),
                at((9, 15, 3), 250_000_000),
                Some(Severity::Warning),
                vec![("message", text("Retry {Attempt}"))],
            ),
            // Limitation: CLEF leaves `@l` out for Information; the
            // severity is missing, not guessed.
            record(
                (5, 1),
                at((9, 15, 4), 0),
                None,
                vec![("message", text("Serilog omits @l for Information"))],
            ),
            record(
                (6, 1),
                Ts::Missing,
                Some(Severity::Info),
                vec![("message", text("no timestamp"))],
            ),
            // Limitation: the fraction is required.
            record(
                (7, 1),
                Ts::Invalid,
                Some(Severity::Info),
                vec![("message", text("no fraction"))],
            ),
        ],
    );
}

#[test]
fn serilog_text_reads_the_default_file_template_and_exceptions() {
    check_fixture(
        BuiltinProfile::SerilogText,
        "serilog-text.log",
        &[
            record(
                (1, 1),
                at((8, 15, 0), 123_000_000),
                Some(Severity::Info),
                vec![],
            ),
            record(
                (2, 1),
                at((8, 15, 1), 456_000_000),
                Some(Severity::Warning),
                vec![],
            ),
            record(
                (3, 3),
                at((9, 15, 2), 789_000_000),
                Some(Severity::Error),
                vec![],
            ),
            record((6, 1), at((9, 15, 3), 0), Some(Severity::Critical), vec![]),
            record((7, 1), at((9, 15, 4), 0), Some(Severity::Debug), vec![]),
            record((8, 1), at((9, 15, 5), 0), Some(Severity::Trace), vec![]),
        ],
    );
}

#[test]
fn log4j_reads_the_iso8601_pattern_layout_and_stack_traces() {
    let fields =
        |thread: &str, logger: &str| vec![("thread", text(thread)), ("logger", text(logger))];
    check_fixture(
        BuiltinProfile::Log4j,
        "log4j.log",
        &[
            record(
                (1, 1),
                at((9, 15, 0), 123_000_000),
                Some(Severity::Info),
                fields("main", "com.example.App"),
            ),
            record(
                (2, 1),
                at((9, 15, 1), 456_000_000),
                Some(Severity::Warning),
                fields("pool-1-thread-2", "com.example.Disk"),
            ),
            record(
                (3, 4),
                at((9, 15, 2), 789_000_000),
                Some(Severity::Error),
                fields("http-nio-8080-exec-1", "com.example.Orders"),
            ),
            record(
                (7, 1),
                at((9, 15, 3), 0),
                Some(Severity::Critical),
                fields("main", "com.example.App"),
            ),
            record(
                (8, 1),
                at((9, 15, 4), 0),
                Some(Severity::Debug),
                fields("main", "com.example.App$Inner"),
            ),
        ],
    );
}

#[test]
fn iis_w3c_reads_the_default_fields_in_utc_and_skips_directives() {
    let directive = |line| record((line, 1), Ts::Missing, None, vec![]);
    check_fixture(
        BuiltinProfile::IisW3c,
        "iis-w3c.log",
        &[
            directive(1),
            directive(2),
            directive(3),
            directive(4),
            record(
                (5, 1),
                at((9, 15, 0), 0),
                None,
                vec![
                    ("method", text("GET")),
                    ("uri_stem", text("/index.html")),
                    ("client_ip", text("198.51.100.7")),
                    ("status", Integer(200)),
                    ("time_taken", Integer(15)),
                ],
            ),
            record(
                (6, 1),
                at((9, 15, 1), 0),
                None,
                vec![
                    ("method", text("POST")),
                    ("uri_stem", text("/api/orders")),
                    ("client_ip", text("198.51.100.8")),
                    ("status", Integer(500)),
                    ("time_taken", Integer(1234)),
                ],
            ),
        ],
    );
}

#[test]
fn nginx_access_reads_the_combined_format() {
    check_fixture(
        BuiltinProfile::NginxAccess,
        "nginx-access.log",
        &[
            record(
                (1, 1),
                at((9, 15, 0), 0),
                None,
                vec![
                    ("client_ip", text("192.0.2.10")),
                    ("method", text("GET")),
                    ("path", text("/orders")),
                    ("status", Integer(200)),
                    ("body_bytes", Integer(512)),
                    ("user_agent", text("curl/8.0")),
                ],
            ),
            record(
                (2, 1),
                at((9, 15, 1), 0),
                None,
                vec![
                    ("client_ip", text("198.51.100.7")),
                    ("method", text("POST")),
                    ("path", text("/api/orders?id=42")),
                    ("status", Integer(201)),
                    ("body_bytes", Integer(0)),
                    ("user_agent", text("Mozilla/5.0 (Windows NT 10.0)")),
                ],
            ),
            // A request line that is not HTTP (escaped bytes): no method or
            // path, the rest still read.
            record(
                (3, 1),
                at((9, 15, 2), 0),
                None,
                vec![
                    ("client_ip", text("203.0.113.5")),
                    ("status", Integer(400)),
                    ("body_bytes", Integer(157)),
                    ("user_agent", text("-")),
                ],
            ),
        ],
    );
}

#[test]
fn nginx_error_reads_every_level_and_connection_numbers() {
    let pid = || ("pid", Integer(1234));
    check_fixture(
        BuiltinProfile::NginxError,
        "nginx-error.log",
        &[
            record((1, 1), at((9, 15, 0), 0), Some(Severity::Info), vec![pid()]),
            record(
                (2, 1),
                at((9, 15, 1), 0),
                Some(Severity::Error),
                vec![pid(), ("connection", Integer(7))],
            ),
            record(
                (3, 1),
                at((9, 15, 2), 0),
                Some(Severity::Warning),
                vec![pid(), ("connection", Integer(8))],
            ),
            record(
                (4, 1),
                at((9, 15, 3), 0),
                Some(Severity::Critical),
                vec![pid(), ("connection", Integer(9))],
            ),
            record(
                (5, 1),
                at((9, 15, 4), 0),
                Some(Severity::Critical),
                vec![pid()],
            ),
            record(
                (6, 1),
                at((9, 15, 5), 0),
                Some(Severity::Debug),
                vec![pid()],
            ),
        ],
    );
}
