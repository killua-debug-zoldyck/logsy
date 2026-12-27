//! Every kind of error, in place and in the totals.

use logsy_app::PreviewFrom;
use logsy_parser::{BuiltinProfile, Previewed, PreviewedTimestampError};

use crate::support::{Bench, some, text_in_utc};
use crate::viewing::{PROFILE, failure, preview, previewed, seconds, with_profile};

#[test]
fn every_timestamp_error_is_in_place_and_totalled() {
    let contents =
        "no time at all\n2026-13-01 09:00:00.000 INFO a\n2026-03-01 09:00:00.000 INFO b\n";
    let mut choice = text_in_utc();
    let (_bench, _, report) = previewed(contents, &choice);
    let times = |report: &logsy_app::PreviewReport| {
        let totals = report.preview.totals.timestamps;
        (totals.read, totals.missing, totals.invalid, totals.unplaced)
    };
    assert_eq!(report.preview.records[0].timestamp, Previewed::Missing);
    assert!(matches!(
        report.preview.records[1].timestamp,
        Previewed::Invalid {
            error: PreviewedTimestampError::Invalid(_),
            ..
        }
    ));
    assert_eq!(times(&report), (1, 1, 1, 0));
    // Without a zone the good one has no place.
    choice.time_zone = None;
    let (_bench, _, report) = previewed("2026-03-01 09:00:00.000 INFO b\n", &choice);
    assert!(matches!(
        report.preview.records[0].timestamp,
        Previewed::Invalid {
            error: PreviewedTimestampError::Unplaced(_),
            ..
        }
    ));
    assert_eq!(times(&report), (0, 0, 0, 1));
}

#[test]
fn a_chosen_zone_and_year_change_the_answer() {
    let profile = "schema_version = 1\nname = \"short\"\n[timestamp]\n\
                   pattern = '^(?<timestamp>\\S+ \\S+)'\nformat = \"%m-%d %H:%M\"\n";
    let mut choice = with_profile(profile);
    choice.time_zone = Some("+02:00".to_owned());
    let (_bench, _, report) = previewed("01-01 02:00 a\n", &choice);
    assert_eq!(report.preview.totals.timestamps.unplaced, 1, "no year");
    choice.reference_year = Some(1970);
    let (_bench, _, report) = previewed("01-01 02:00 a\n", &choice);
    assert_eq!(seconds(&report), [Some(0)]);
}

#[test]
fn severity_errors_are_in_place_and_totalled() {
    let (_bench, _, report) = previewed("10 lower\n20 LOUD a\n30 WARN b\n", &with_profile(PROFILE));
    let records = &report.preview.records;
    assert_eq!(records[0].severity, Previewed::Missing);
    assert!(matches!(records[1].severity, Previewed::Invalid { .. }));
    let totals = report.preview.totals.severities;
    assert_eq!(
        (totals.read, totals.missing, totals.unrecognized),
        (1, 1, 1)
    );
}

#[test]
fn field_errors_are_in_place_and_totalled() {
    let (_bench, _, report) = previewed(
        "10 INFO took=fast\n20 INFO took=3 user=a\n",
        &with_profile(PROFILE),
    );
    let records = &report.preview.records;
    assert!(matches!(records[0].fields[0], Previewed::Invalid { .. }));
    assert_eq!(records[0].fields[1], Previewed::Missing);
    let took = some(report.preview.totals.fields.first());
    assert_eq!((took.values, took.missing, took.invalid), (1, 0, 1));
    let user = some(report.preview.totals.fields.last());
    assert_eq!((user.values, user.missing, user.invalid), (1, 1, 0));
}

#[test]
fn a_bad_zone_and_a_bad_profile_fail_with_the_reason() {
    let mut bench = Bench::new();
    let source = bench.log("app.log", "10 INFO a\n", Default::default());
    let mut choice = with_profile(PROFILE);
    choice.time_zone = Some("Nowhere/Town".to_owned());
    preview(&mut bench, source, &choice, PreviewFrom::Start);
    let why = failure(&mut bench);
    assert!(why.contains("Nowhere/Town"), "{why}");
    let bad = PROFILE.replace("type = \"integer\"", "type = \"colour\"");
    preview(&mut bench, source, &with_profile(&bad), PreviewFrom::Start);
    let why = failure(&mut bench);
    assert!(why.contains("type") && why.contains("line 11"), "{why}");
}

#[test]
fn a_choice_without_a_profile_fails_with_the_reason() {
    let mut bench = Bench::new();
    let source = bench.log("app.log", "10 INFO a\n", Default::default());
    let choice = logsy_app::ReadingChoice::default();
    preview(&mut bench, source, &choice, PreviewFrom::Start);
    assert_eq!(failure(&mut bench), "no profile is chosen for it");
}

#[test]
fn a_file_that_did_not_open_fails_with_the_reason() {
    let mut bench = Bench::new();
    let gone = bench.folder.join("gone.log");
    crate::support::must(bench.bench().session_mut().open(&gone));
    bench.settle();
    let source = bench.bench().session().sources()[0].id();
    let mut choice = text_in_utc();
    choice.set_builtin(Some(BuiltinProfile::GenericText));
    preview(&mut bench, source, &choice, PreviewFrom::Start);
    let why = failure(&mut bench);
    assert!(why.starts_with("the file is not open: "), "{why}");
}

#[test]
fn a_closed_source_says_so() {
    let mut bench = Bench::new();
    let source = logsy_model::SourceId::from_raw(99);
    bench
        .bench()
        .preview(source, &with_profile(PROFILE), PreviewFrom::Start);
    let stage = some(bench.bench().preview_state()).stage.clone();
    let closed = "the source was closed".to_owned();
    assert_eq!(stage, logsy_app::PreviewStage::Failed(closed));
}

#[test]
fn of_a_very_long_wrong_text_only_the_start_is_read() {
    let line = format!("10 {} a\n", "L".repeat(5_000));
    let (_bench, _, report) = previewed(&line, &with_profile(PROFILE));
    let wrong = some(report.invalid[0].severity.clone());
    let wrong = some(wrong.ok());
    // The bound of the texts of results, 1 KiB.
    assert_eq!((wrong.text.len(), wrong.is_cut_off), (1_024, true));
}
