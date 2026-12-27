//! What a preview says of each record.

use logsy_app::PreviewFrom;
use logsy_parser::{BuiltinProfile, FieldValue, Previewed, Severity};

use crate::support::{Bench, some, text_in_utc};
use crate::viewing::{PROFILE, lines, preview, previewed, report, seconds, with_profile};

#[test]
fn from_the_start_each_record_has_time_level_and_fields() {
    let (_bench, _, report) = previewed(
        "10 INFO took=5 user=ann start\n20 ERROR took=7 user=bo failed\n  at somewhere\n",
        &with_profile(PROFILE),
    );
    assert_eq!(seconds(&report), [Some(10), Some(20)]);
    assert_eq!(
        lines(&report),
        [
            "10 INFO took=5 user=ann start",
            "20 ERROR took=7 user=bo failed"
        ]
    );
    let second = &report.preview.records[1];
    assert_eq!(second.event.lines().first(), 2);
    assert_eq!(second.severity.value(), Some(&Severity::Error));
    let took = some(second.fields[0].value());
    assert_eq!(took.value, FieldValue::Integer(7));
    assert_eq!(report.preview.totals.records, 2);
    assert_eq!(report.preview.totals.fields[1].values, 2);
    assert!(report.preview.complete);
    assert_eq!(report.from_line, None);
}

#[test]
fn a_headless_and_a_truncated_record_are_flagged() {
    let mut config = logsy_app::WorkbenchConfig::default();
    config.session.reads = crate::support::must(logsy_io::ReadLimits::new(64));
    config.search.reading = crate::support::must(logsy_parser::SearchConfig::new(64, 4096));
    let mut bench = Bench::with(config);
    let contents = format!("  before any time\n10 INFO {}\n", "x".repeat(100));
    let source = bench.log("app.log", &contents, Default::default());
    preview(
        &mut bench,
        source,
        &with_profile(PROFILE),
        PreviewFrom::Start,
    );
    let report = report(&mut bench);
    let records = &report.preview.records;
    assert!(records[0].headless && !records[0].truncated);
    assert!(!records[1].headless && records[1].truncated);
    assert_eq!(report.preview.totals.headless, 1);
    assert_eq!(report.preview.totals.truncated, 1);
}

#[test]
fn an_empty_file_previews_nothing() {
    let (_bench, _, report) = previewed("", &with_profile(PROFILE));
    assert!(report.preview.records.is_empty());
    assert!(report.lines.is_empty());
    assert!(report.preview.complete);
}

#[test]
fn the_limit_stops_and_says_there_is_more() {
    let contents: String = (0..150).map(|n| format!("{n} INFO a\n")).collect();
    let (_bench, _, report) = previewed(&contents, &with_profile(PROFILE));
    assert_eq!(report.preview.records.len(), 100);
    assert_eq!(report.lines.len(), 100);
    assert!(!report.preview.complete);
}

#[test]
fn preview_changes_no_choice_and_does_not_pause_following() {
    let mut bench = Bench::new();
    let source = bench.log(
        "app.log",
        "2026-03-01 09:15:00.000 INFO a\n",
        Default::default(),
    );
    let mut choice = text_in_utc();
    choice.set_builtin(Some(BuiltinProfile::GenericText));
    preview(&mut bench, source, &choice, PreviewFrom::Start);
    assert!(matches!(
        report(&mut bench).preview.records[0].timestamp,
        Previewed::Value { .. }
    ));
    let session = bench.bench().session();
    assert_eq!(some(session.source(source)).reading().profile, None);
    bench.append("app.log", "2026-03-01 09:15:01.000 INFO b\n");
    bench.wait("the appended line", |bench| {
        bench
            .view()
            .is_some_and(|view| view.now.line_count == 2 && view.follow.anchor().is_none())
    });
}
