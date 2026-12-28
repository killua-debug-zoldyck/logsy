//! Selected records are written byte for byte with their provenance, and
//! the sources do not change.

use logsy_io::ReadLimits;
use logsy_model::{FileGeneration, SourceId};
use logsy_workspace::{EvidenceContent, EvidenceSource, ExportOutcome, export_evidence};

use crate::support::{TempDir, UTF8, event, fingerprint, json_path, manifest, must, open};

const APP: &[u8] = b"2026-03-01 INFO start\r\n2026-03-01 ERROR failed\r\n  at Example.run()\r\n2026-03-01 INFO done\r\n";

#[test]
fn records_are_copied_byte_for_byte_with_their_provenance() {
    let dir = TempDir::new("copy");
    let app = dir.file("logs/app.log", APP);
    // Bytes that are not text: invalid UTF-8 and a NUL.
    let raw = dir.file("logs/raw.bin", b"head\xff\xfe\x00tail\n");
    let before = [fingerprint(&app), fingerprint(&raw)];
    let (app_reader, raw_reader) = (
        open(&app, ReadLimits::default()),
        open(&raw, ReadLimits::default()),
    );
    let sources = [
        EvidenceSource {
            reader: &app_reader,
            encoding: UTF8,
            source: SourceId::from_raw(1),
            generation: FileGeneration::FIRST,
        },
        EvidenceSource {
            reader: &raw_reader,
            encoding: UTF8,
            source: SourceId::from_raw(7),
            generation: FileGeneration::from_raw(2),
        },
    ];
    // The ERROR record with its stack trace (lines 2–3), then a span of
    // the binary source, then the first record, each after a line feed
    // that ends the one before it.
    let records = [
        event(1, 0, (23, 66), (2, 2)),
        event(7, 2, (4, 8), (1, 1)),
        event(1, 0, (0, 21), (1, 1)),
    ];
    let target = dir.path().join("export");
    let outcome = must(
        export_evidence(
            &target,
            &sources,
            &records,
            EvidenceContent::UnredactedRaw,
            &logsy_model::CancellationToken::new(),
        ),
        "export",
    );
    let ExportOutcome::Completed(summary) = outcome else {
        panic!("{outcome:?}");
    };
    assert_eq!((summary.records, summary.bytes), (3, 43 + 1 + 4 + 1 + 21));

    let exported = must(std::fs::read(target.join("records.raw")), "read records");
    let mut expected = APP[23..66].to_vec();
    expected.extend_from_slice(b"\n\xff\xfe\x00t\n");
    expected.extend_from_slice(&APP[0..21]);
    assert_eq!(exported, expected);

    let app_path = json_path(&app);
    let raw_path = json_path(&raw);
    assert_eq!(
        manifest(&target),
        format!(
            "{{\"format\":\"logsy-evidence\",\"version\":2,\"redacted\":false,\"records_file\":\"records.raw\"}}\n\
             {{\"record\":0,\"source\":1,\"path\":{app_path},\"generation\":0,\"span\":{{\"start\":23,\"end\":66}},\"lines\":{{\"first\":2,\"count\":2}},\"export_span\":{{\"start\":0,\"end\":43}}}}\n\
             {{\"record\":1,\"source\":7,\"path\":{raw_path},\"generation\":2,\"span\":{{\"start\":4,\"end\":8}},\"lines\":{{\"first\":1,\"count\":1}},\"export_span\":{{\"start\":44,\"end\":48}}}}\n\
             {{\"record\":2,\"source\":1,\"path\":{app_path},\"generation\":0,\"span\":{{\"start\":0,\"end\":21}},\"lines\":{{\"first\":1,\"count\":1}},\"export_span\":{{\"start\":49,\"end\":70}}}}\n\
             {{\"complete\":true,\"records\":3,\"bytes\":70}}\n"
        )
    );

    drop((app_reader, raw_reader));
    assert_eq!(
        [fingerprint(&app), fingerprint(&raw)],
        before,
        "the sources changed"
    );
}

#[test]
fn records_longer_than_the_read_limit_are_copied_in_pieces() {
    let dir = TempDir::new("pieces");
    let long: Vec<u8> = (0..10_000u32).map(|index| (index % 251) as u8).collect();
    let path = dir.file("long.log", &long);
    let reader = open(&path, must(ReadLimits::new(256), "limits"));
    let sources = [EvidenceSource {
        reader: &reader,
        encoding: UTF8,
        source: SourceId::from_raw(1),
        generation: FileGeneration::FIRST,
    }];
    let target = dir.path().join("export");
    must(
        export_evidence(
            &target,
            &sources,
            &[event(1, 0, (100, 9_900), (1, 1))],
            EvidenceContent::UnredactedRaw,
            &logsy_model::CancellationToken::new(),
        ),
        "export",
    );
    assert_eq!(
        must(std::fs::read(target.join("records.raw")), "read"),
        &long[100..9_900]
    );
}

#[test]
fn paths_are_written_as_escaped_json() {
    let dir = TempDir::new("names");
    let path = dir.file("évidence ü 日志\\app (1).log", b"x\n");
    let reader = open(&path, ReadLimits::default());
    let sources = [EvidenceSource {
        reader: &reader,
        encoding: UTF8,
        source: SourceId::from_raw(1),
        generation: FileGeneration::FIRST,
    }];
    let target = dir.path().join("export");
    must(
        export_evidence(
            &target,
            &sources,
            &[event(1, 0, (0, 1), (1, 1))],
            EvidenceContent::UnredactedRaw,
            &logsy_model::CancellationToken::new(),
        ),
        "export",
    );
    let text = manifest(&target);
    assert!(text.contains(&json_path(&path)), "{text}");
    assert!(text.contains("évidence ü 日志\\\\app (1).log"), "{text}");
}

#[test]
fn an_empty_selection_writes_an_empty_complete_export() {
    let dir = TempDir::new("empty");
    let target = dir.path().join("export");
    let outcome = must(
        export_evidence(
            &target,
            &[],
            &[],
            EvidenceContent::UnredactedRaw,
            &logsy_model::CancellationToken::new(),
        ),
        "export",
    );
    assert!(matches!(outcome, ExportOutcome::Completed(summary) if summary.records == 0));
    assert_eq!(must(std::fs::read(target.join("records.raw")), "read"), b"");
    assert!(manifest(&target).ends_with("{\"complete\":true,\"records\":0,\"bytes\":0}\n"));
}
