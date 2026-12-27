//! Severities in common spellings are recognised; unknown and missing ones
//! are flagged.

use logsy_parser::{Severity, SeverityExtraction};

use crate::support::severity_rule;

#[test]
fn common_spellings_map_to_one_level_each() {
    let cases = [
        (
            Severity::Trace,
            ["TRACE", "trc", "Verbose", "VRB", "V"].as_slice(),
        ),
        (Severity::Debug, ["DEBUG", "dbg", "D"].as_slice()),
        (
            Severity::Info,
            ["INFO", "inf", "Information", "NOTICE", "I"].as_slice(),
        ),
        (
            Severity::Warning,
            ["WARN", "Warning", "WRN", "W"].as_slice(),
        ),
        (Severity::Error, ["ERROR", "err", "SEVERE", "E"].as_slice()),
        (
            Severity::Critical,
            ["FATAL", "FTL", "CRITICAL", "crit", "EMERG", "ALERT", "F"].as_slice(),
        ),
    ];
    let rule = severity_rule();
    for (level, spellings) in cases {
        for spelling in spellings {
            assert_eq!(
                rule.extract(&format!("{spelling} message")),
                SeverityExtraction::Parsed(level),
                "{spelling}"
            );
        }
    }
}

#[test]
fn levels_are_ordered_by_severity() {
    assert!(Severity::Trace < Severity::Debug);
    assert!(Severity::Debug < Severity::Info);
    assert!(Severity::Info < Severity::Warning);
    assert!(Severity::Warning < Severity::Error);
    assert!(Severity::Error < Severity::Critical);
    assert_eq!(Severity::Warning.name(), "warning");
}

#[test]
fn an_unknown_level_is_flagged_with_its_text() {
    let line = "LOUD message";

    match severity_rule().extract(line) {
        SeverityExtraction::Unrecognized { span } => assert_eq!(&line[span], "LOUD"),
        other => panic!("expected unrecognised, got {other:?}"),
    }
}

#[test]
fn a_line_without_a_level_is_flagged_missing() {
    assert_eq!(severity_rule().extract("  "), SeverityExtraction::Missing);
}
