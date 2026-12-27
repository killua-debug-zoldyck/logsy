//! Levels of formats that are in use.

use logsy_parser::Severity::{self, Critical, Debug, Error, Info, Trace, Warning};

use crate::support::level;

#[track_caller]
fn check(line: &str, word: &str, severity: Severity) {
    assert_eq!(level(line), Some((word, severity)), "{line}");
}

#[test]
fn a_level_in_square_brackets_is_found_in_any_case() {
    for (line, word, severity) in [
        (
            "2025-01-01 00:00:00.000Z [INFORMATION] WEB-04 w3wp[4004] TraceId=a7c3 Request starting",
            "INFORMATION",
            Info,
        ),
        (
            "2025-01-01 00:00:00.000Z [WARN] WEB-04 w3wp[4004] Cache",
            "WARN",
            Warning,
        ),
        (
            "2025/01/01 12:00:00 [error] 31#31: *1 open() failed",
            "error",
            Error,
        ),
        ("2025/01/01 12:00:00 [crit] 31#31: *1 SSL", "crit", Critical),
        (
            "[2025-01-01 12:00:00,123] [main] [Warning] text",
            "Warning",
            Warning,
        ),
        ("12:00:00 [DBG] text", "DBG", Debug),
        ("12:00:00[ERR] text", "ERR", Error),
        ("[INFO ] padded", "INFO", Info),
        ("[ verbose ] padded", "verbose", Trace),
        ("[ERROR] Failed to execute goal", "ERROR", Error),
        (
            "[SYSTEM] [FATAL] the category comes first",
            "FATAL",
            Critical,
        ),
        ("[Wed Jan 01 12:00:00 2025] [notice] Apache", "notice", Info),
    ] {
        check(line, word, severity);
    }
}

#[test]
fn a_level_in_capitals_is_found_without_brackets() {
    for (line, word, severity) in [
        (
            "2026-01-01 00:00:00.000 INFO  [worker-5] Payment",
            "INFO",
            Info,
        ),
        (
            "2025-01-01T12:00:00.123+01:00 ERROR 1 --- [main] c.e.App : x",
            "ERROR",
            Error,
        ),
        (
            "2025-01-01 12:00:00,123 [main] DEBUG org.example.App - x",
            "DEBUG",
            Debug,
        ),
        (
            "2025-01-01 12:00:00 - my.module - WARNING - text",
            "WARNING",
            Warning,
        ),
        (
            "2025-01-01 12:00:00 UTC ERROR: relation does not exist",
            "ERROR",
            Error,
        ),
        ("1/1/2025 12:00:00 PM WARN text", "WARN", Warning),
        (
            "Jan  1 12:00:00 web-04 app[123]: CRITICAL out of memory",
            "CRITICAL",
            Critical,
        ),
        ("2025-01-01|12:00:00|FATAL|text", "FATAL", Critical),
        ("2025-01-01 12:00:00;TRACE;text", "TRACE", Trace),
        ("2025-01-01,ERROR,text", "ERROR", Error),
        ("2025-01-01\tWARN\ttext", "WARN", Warning),
        ("SEVERE: Servlet threw an exception", "SEVERE", Error),
        ("WARN:org.eclipse.jetty:text", "WARN", Warning),
        ("12:00:00.123 <ERROR> text", "ERROR", Error),
        ("(WARN) text", "WARN", Warning),
        ("[ERROR 12:00:00] text", "ERROR", Error),
        ("[12:00:00 INF] Serilog on the console", "INF", Info),
        ("12:00:00:ERROR:text", "ERROR", Error),
        ("INFO", "INFO", Info),
    ] {
        check(line, word, severity);
    }
}

#[test]
fn a_level_is_found_behind_the_name_of_its_field() {
    for line in [
        r#"{"time":"2025-01-01T00:00:00Z","level":"ERROR","msg":"x"}"#,
        r#"{"time":"2025-01-01T00:00:00Z","Severity": "ERROR","msg":"x"}"#,
        "time=2025-01-01T00:00:00Z level=ERROR msg=x",
        r#"ts=1 log_level="ERROR" msg=x"#,
        "level: ERROR",
    ] {
        check(line, "ERROR", Error);
    }
}

#[test]
fn the_first_level_counts() {
    check("12:00:00 [INFO] retry after [ERROR]", "INFO", Info);
    check("12:00:00 INFO [ERROR] was handled", "INFO", Info);
}

#[test]
fn text_of_other_scripts_before_it_does_not_move_the_place() {
    check("12:00:00 Zürich-東京 [ERROR] x", "ERROR", Error);
}
