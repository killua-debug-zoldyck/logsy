//! When redaction cannot be complete, the export stops.

use std::fs;

use logsy_io::ReadLimits;
use logsy_model::{CancellationToken, FileGeneration};
use logsy_search::SearchConfig;
use logsy_workspace::{
    EvidenceContent, EvidenceSource, ExportError, ExportOutcome, export_evidence,
};

use crate::support::{Source, contains, literal, must, record, rules, with_config};

#[test]
fn a_line_too_long_to_search_completely_stops_the_export() {
    let text = format!("ok\n{} secret\n", "a".repeat(100));
    let source = Source::new(text.as_bytes());
    let config = must(SearchConfig::new(16, 64));
    let rules = with_config(vec![literal("secret", "x")], config);
    let records = [record(0, 2, 1, 1), record(3, text.len() - 1, 2, 1)];

    let error = source.export(&records, &rules).expect_err("too long");

    assert!(
        matches!(
            error,
            ExportError::LineTooLongToRedact {
                record: 1,
                line: 2,
                max: 64
            }
        ),
        "{error}"
    );
    let message = error.to_string();
    assert!(
        message.contains("remove that record's bookmark") && message.contains("choose raw"),
        "says what the window allows: {message}"
    );
    assert!(
        !message.contains("raise") && !message.contains("maximum line length"),
        "advises no setting the window lacks: {message}"
    );
    assert!(!contains(&source.exported("records.redacted"), b"aaa"));
    assert!(!source.manifest().contains("\"complete\""));
}

#[test]
fn a_line_of_exactly_the_limit_is_redacted() {
    let text = format!("{}secret\n", "a".repeat(58));
    let source = Source::new(text.as_bytes());
    let config = must(SearchConfig::new(16, 64));
    let rules = with_config(vec![literal("secret", "x")], config);
    must(source.export(&[record(0, 64, 1, 1)], &rules));
    assert_eq!(
        source.exported("records.redacted"),
        format!("{}x", "a".repeat(58)).as_bytes()
    );
}

#[test]
fn a_record_the_source_no_longer_holds_is_refused() {
    let source = Source::new(b"short\n");
    let rules = rules(vec![literal("secret", "x")]);
    let error = source
        .export(&[record(0, 50, 1, 1)], &rules)
        .expect_err("beyond the end");
    assert!(
        matches!(error, ExportError::RecordUnavailable { record: 0, .. }),
        "{error}"
    );
}

#[test]
fn a_record_of_another_generation_is_refused() {
    let source = Source::new(b"secret\n");
    let rules = rules(vec![literal("secret", "x")]);
    let rotated = EvidenceSource {
        generation: FileGeneration::from_raw(1),
        ..source.evidence()
    };
    let error = export_evidence(
        &source.folder.join("export"),
        &[rotated],
        &[record(0, 6, 1, 1)],
        EvidenceContent::Redacted(&rules),
        &CancellationToken::new(),
    )
    .expect_err("stale");
    assert!(
        matches!(error, ExportError::StaleGeneration { .. }),
        "{error}"
    );
}

#[test]
fn a_reader_with_a_small_read_limit_still_redacts_everything() {
    let text = "one secret two secret three\n";
    let source = Source::with_limits(text.as_bytes(), must(ReadLimits::new(5)));
    must(source.export(
        &[record(0, text.len() - 1, 1, 1)],
        &rules(vec![literal("secret", "x")]),
    ));
    assert_eq!(source.exported("records.redacted"), b"one x two x three");
}

#[test]
fn a_cancelled_export_is_not_marked_complete() {
    let source = Source::new(b"secret\n");
    let rules = rules(vec![literal("secret", "x")]);
    let cancel = CancellationToken::new();
    cancel.cancel();
    let target = source.folder.join("export");
    let outcome = must(export_evidence(
        &target,
        &[source.evidence()],
        &[record(0, 6, 1, 1)],
        EvidenceContent::Redacted(&rules),
        &cancel,
    ));
    assert!(matches!(outcome, ExportOutcome::Cancelled { records: 0 }));
    assert!(!source.manifest().contains("\"complete\""));
    assert_eq!(must(fs::read(target.join("records.redacted"))), b"");
}
