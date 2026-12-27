//! An export only ever creates new files: an existing path is refused and
//! left as it was.

use std::fs;

use logsy_io::ReadLimits;
use logsy_model::{CancellationToken, FileGeneration, SourceId};
use logsy_workspace::{EvidenceContent, EvidenceSource, ExportError, export_evidence};

use crate::support::{TempDir, UTF8, event, fingerprint, must, open};

#[test]
fn an_existing_folder_is_refused_and_left_untouched() {
    let dir = TempDir::new("existing-folder");
    let source = dir.file("app.log", b"line\n");
    let target = dir.path().join("export");
    must(fs::create_dir(&target), "create target");
    let kept = dir.file("export/records.raw", b"precious");
    let reader = open(&source, ReadLimits::default());
    let sources = [EvidenceSource {
        reader: &reader,
        encoding: UTF8,
        source: SourceId::from_raw(1),
        generation: FileGeneration::FIRST,
    }];
    let error = export_evidence(
        &target,
        &sources,
        &[event(1, 0, (0, 4), (1, 1))],
        EvidenceContent::UnredactedRaw,
        &CancellationToken::new(),
    )
    .expect_err("existing folder");
    assert!(
        matches!(error, ExportError::DestinationExists { .. }),
        "{error:?}"
    );
    assert!(error.to_string().contains("choose a new folder"), "{error}");
    assert_eq!(must(fs::read(&kept), "read"), b"precious");
    assert_eq!(must(fs::read_dir(&target), "list").count(), 1);
}

#[test]
fn an_existing_file_is_refused_and_left_untouched() {
    let dir = TempDir::new("existing-file");
    let target = dir.file("export", b"not a folder");
    let before = fingerprint(&target);
    let error = export_evidence(
        &target,
        &[],
        &[],
        EvidenceContent::UnredactedRaw,
        &CancellationToken::new(),
    )
    .expect_err("existing file");
    assert!(
        matches!(error, ExportError::DestinationExists { .. }),
        "{error:?}"
    );
    assert_eq!(fingerprint(&target), before);
}

#[test]
fn a_source_is_never_a_destination() {
    let dir = TempDir::new("source-as-target");
    let source = dir.file("app.log", b"line\n");
    let before = fingerprint(&source);
    let reader = open(&source, ReadLimits::default());
    let sources = [EvidenceSource {
        reader: &reader,
        encoding: UTF8,
        source: SourceId::from_raw(1),
        generation: FileGeneration::FIRST,
    }];
    let error = export_evidence(
        &source,
        &sources,
        &[event(1, 0, (0, 4), (1, 1))],
        EvidenceContent::UnredactedRaw,
        &CancellationToken::new(),
    )
    .expect_err("source path");
    assert!(
        matches!(error, ExportError::DestinationExists { .. }),
        "{error:?}"
    );
    drop(reader);
    assert_eq!(fingerprint(&source), before);
}

#[test]
fn an_existing_empty_folder_is_refused_and_stays_empty() {
    let dir = TempDir::new("empty-folder");
    let target = dir.path().join("export");
    must(fs::create_dir(&target), "create target");
    let error = export_evidence(
        &target,
        &[],
        &[],
        EvidenceContent::UnredactedRaw,
        &CancellationToken::new(),
    )
    .expect_err("existing folder");
    assert!(
        matches!(error, ExportError::DestinationExists { .. }),
        "{error:?}"
    );
    assert_eq!(must(fs::read_dir(&target), "list").count(), 0);
}
