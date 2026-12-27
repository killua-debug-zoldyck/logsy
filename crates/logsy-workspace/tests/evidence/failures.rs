//! Records that cannot be exported exactly stop the export with a typed
//! error, and an incomplete export is never marked complete.

use logsy_io::ReadLimits;
use logsy_model::{CancellationToken, FileGeneration, SourceId};
use logsy_workspace::{
    EvidenceContent, EvidenceSource, ExportError, ExportOutcome, export_evidence,
};

use crate::support::{TempDir, UTF8, event, fingerprint, manifest, must, open};

fn one_source(dir: &TempDir, bytes: &[u8]) -> std::path::PathBuf {
    dir.file("app.log", bytes)
}

#[test]
fn a_record_of_another_generation_is_refused() {
    let dir = TempDir::new("stale");
    let path = one_source(&dir, b"line one\nline two\n");
    let reader = open(&path, ReadLimits::default());
    let sources = [EvidenceSource {
        reader: &reader,
        encoding: UTF8,
        source: SourceId::from_raw(1),
        generation: FileGeneration::from_raw(3),
    }];
    let target = dir.path().join("export");
    let error = export_evidence(
        &target,
        &sources,
        &[event(1, 3, (0, 8), (1, 1)), event(1, 2, (9, 17), (2, 1))],
        EvidenceContent::UnredactedRaw,
        &CancellationToken::new(),
    )
    .expect_err("stale generation");
    assert!(
        matches!(error, ExportError::StaleGeneration { record: 1, .. }),
        "{error:?}"
    );
    assert!(!manifest(&target).contains("\"complete\""));
}

#[test]
fn a_record_of_an_unknown_source_is_refused() {
    let dir = TempDir::new("unknown");
    let target = dir.path().join("export");
    let error = export_evidence(
        &target,
        &[],
        &[event(9, 0, (0, 1), (1, 1))],
        EvidenceContent::UnredactedRaw,
        &CancellationToken::new(),
    )
    .expect_err("unknown source");
    assert!(
        matches!(error, ExportError::UnknownSource { record: 0, .. }),
        "{error:?}"
    );
}

#[test]
fn a_record_beyond_the_end_of_its_source_is_refused() {
    let dir = TempDir::new("beyond");
    let path = one_source(&dir, b"short\n");
    let before = fingerprint(&path);
    let reader = open(&path, ReadLimits::default());
    let sources = [EvidenceSource {
        reader: &reader,
        encoding: UTF8,
        source: SourceId::from_raw(1),
        generation: FileGeneration::FIRST,
    }];
    let target = dir.path().join("export");
    let error = export_evidence(
        &target,
        &sources,
        &[event(1, 0, (2, 50), (1, 1))],
        EvidenceContent::UnredactedRaw,
        &CancellationToken::new(),
    )
    .expect_err("beyond the end");
    assert!(
        matches!(error, ExportError::RecordUnavailable { record: 0, .. }),
        "{error:?}"
    );
    assert!(error.to_string().contains("incomplete"), "{error}");
    assert!(!manifest(&target).contains("\"complete\""));
    drop(reader);
    assert_eq!(fingerprint(&path), before);
}

#[test]
fn a_cancelled_export_is_incomplete_and_says_so() {
    let dir = TempDir::new("cancel");
    let path = one_source(&dir, b"line\n");
    let reader = open(&path, ReadLimits::default());
    let sources = [EvidenceSource {
        reader: &reader,
        encoding: UTF8,
        source: SourceId::from_raw(1),
        generation: FileGeneration::FIRST,
    }];
    let cancel = CancellationToken::new();
    cancel.cancel();
    let target = dir.path().join("export");
    let outcome = must(
        export_evidence(
            &target,
            &sources,
            &[event(1, 0, (0, 4), (1, 1))],
            EvidenceContent::UnredactedRaw,
            &cancel,
        ),
        "export",
    );
    assert!(
        matches!(outcome, ExportOutcome::Cancelled { records: 0 }),
        "{outcome:?}"
    );
    assert!(!manifest(&target).contains("\"complete\""));
}

#[test]
fn cancellation_is_checked_before_every_record_even_an_empty_one() {
    let dir = TempDir::new("cancel-empty");
    let path = one_source(&dir, b"line\n");
    let reader = open(&path, ReadLimits::default());
    let sources = [EvidenceSource {
        reader: &reader,
        encoding: UTF8,
        source: SourceId::from_raw(1),
        generation: FileGeneration::FIRST,
    }];
    let cancel = CancellationToken::new();
    cancel.cancel();
    let target = dir.path().join("export");
    let outcome = must(
        export_evidence(
            &target,
            &sources,
            &[event(1, 0, (2, 2), (1, 1))],
            EvidenceContent::UnredactedRaw,
            &cancel,
        ),
        "export",
    );
    assert!(
        matches!(outcome, ExportOutcome::Cancelled { records: 0 }),
        "{outcome:?}"
    );
}
