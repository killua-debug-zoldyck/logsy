//! Exporting the bookmarked records as evidence, without a
//! window: what an export takes, the bytes it writes, and how it ends.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use logsy_app::{EvidenceChoice, EvidencePick, EvidenceStage, Marked, TabId};
use logsy_model::{ByteOffset, ByteSpan, EventRef, LineRange, Provenance};

use crate::support::{Bench, must, rotate, some};

/// Four CRLF lines of different lengths.
const LOG: &str = "first line\r\nsecond, a bit longer\r\nthird\r\nfourth and last\r\n";

/// Where line `line` (from 1) of [`LOG`] starts, and its bytes without the
/// terminator.
fn line_of(line: usize) -> (ByteOffset, &'static str) {
    let mut start = 0;
    for (number, text) in LOG.split_inclusive("\r\n").enumerate() {
        if number + 1 == line {
            return (ByteOffset::new(start as u64), text.trim_end_matches("\r\n"));
        }
        start += text.len();
    }
    panic!("no line {line}");
}

fn bookmark_lines(bench: &mut Bench, lines: &[usize]) {
    for line in lines {
        bench.bench().toggle_line(line_of(*line).0);
        assert_eq!(bench.bench().take_bookmark_notice(), None, "line {line}");
    }
}

/// Bytes, length and last-write time: what must not change in a source.
fn state_of(path: &Path) -> (Vec<u8>, u64, SystemTime) {
    let meta = must(fs::metadata(path));
    (must(fs::read(path)), meta.len(), must(meta.modified()))
}

fn wait_for_export(bench: &mut Bench) -> EvidenceStage {
    bench.wait("the end of the export", |bench| {
        bench
            .evidence_export()
            .is_some_and(|one| one.stage() != &EvidenceStage::Exporting)
    });
    some(bench.bench().evidence_export()).stage().clone()
}

fn export(bench: &mut Bench, name: &str) -> (PathBuf, EvidenceStage) {
    let destination = bench.folder.join(name);
    bench
        .bench()
        .export_bookmarks(destination.clone(), EvidenceChoice::Raw);
    let stage = wait_for_export(bench);
    (destination, stage)
}

fn manifest(destination: &Path) -> Vec<String> {
    let text = must(fs::read_to_string(destination.join("manifest.jsonl")));
    text.lines().map(str::to_owned).collect()
}

#[test]
fn bookmarked_lines_are_exported_raw_byte_for_byte_in_list_order() {
    let mut bench = Bench::showing(LOG);
    let log = bench.folder.join("app.log");
    let before = state_of(&log);
    bookmark_lines(&mut bench, &[3, 1]);
    assert_eq!(
        bench.bench().evidence_pick(),
        EvidencePick {
            records: 2,
            files: 1,
            left_out: 0
        }
    );

    let (destination, stage) = export(&mut bench, "evidence");
    let expected = format!("{}\n{}", line_of(1).1, line_of(3).1);
    assert_eq!(
        stage,
        EvidenceStage::Exported {
            records: 2,
            bytes: expected.len() as u64,
            records_file: destination.join("records.raw"),
        }
    );
    let status = some(bench.bench().evidence_export());
    assert_eq!(status.destination(), destination.as_path());
    assert_eq!(status.choice(), &EvidenceChoice::Raw);
    assert!(!status.choice().is_redacted());
    assert_eq!(
        must(fs::read(destination.join("records.raw"))),
        expected.as_bytes()
    );
    let lines = manifest(&destination);
    assert!(lines[0].contains("\"redacted\":false"), "{}", lines[0]);
    assert!(
        lines[1].contains("\"lines\":{\"first\":1,\"count\":1}"),
        "{}",
        lines[1]
    );
    assert!(
        lines[2].contains("\"lines\":{\"first\":3,\"count\":1}"),
        "{}",
        lines[2]
    );
    assert!(lines.last().is_some_and(|line| line.contains("complete")));
    assert_eq!(state_of(&log), before, "the source is only read");
}

#[test]
fn a_bookmarked_event_is_exported_with_all_its_lines() {
    let mut bench = Bench::showing(LOG);
    let view = some(bench.bench().view());
    let (source, generation) = (view.source.id(), view.rows.generation());
    // Lines 2 and 3, with the terminator between them but not after.
    let (start, _) = line_of(2);
    let (third, text) = line_of(3);
    let end = ByteOffset::new(third.get() + text.len() as u64);
    let span = must(ByteSpan::new(start, end));
    let event = EventRef::new(
        Provenance::new(source, generation, span),
        must(LineRange::new(2, 2)),
    );
    must(bench.bench().session_mut().bookmarks_mut().toggle(event));
    assert_eq!(bench.bench().evidence_pick().records, 1);

    let (destination, stage) = export(&mut bench, "evidence");
    assert!(
        matches!(stage, EvidenceStage::Exported { records: 1, .. }),
        "{stage:?}"
    );
    assert_eq!(
        must(fs::read(destination.join("records.raw"))),
        b"second, a bit longer\r\nthird"
    );
}

#[test]
fn utf16_lines_are_exported_in_their_own_bytes() {
    let text = "één\r\ntwee\r\n";
    let mut bytes = vec![0xFF, 0xFE];
    bytes.extend(text.encode_utf16().flat_map(u16::to_le_bytes));
    let mut bench = Bench::showing(&bytes);
    // Line 2 starts after the mark and "één\r\n", 2 bytes a unit.
    bench.bench().toggle_line(ByteOffset::new(2 + 5 * 2));
    assert_eq!(bench.bench().take_bookmark_notice(), None);
    let (destination, stage) = export(&mut bench, "evidence");
    assert!(
        matches!(stage, EvidenceStage::Exported { records: 1, .. }),
        "{stage:?}"
    );
    let expected: Vec<u8> = "twee".encode_utf16().flat_map(u16::to_le_bytes).collect();
    assert_eq!(must(fs::read(destination.join("records.raw"))), expected);
}

#[test]
fn without_bookmarks_nothing_is_written() {
    let mut bench = Bench::showing(LOG);
    assert_eq!(bench.bench().evidence_pick(), EvidencePick::default());
    let (destination, stage) = export(&mut bench, "evidence");
    let EvidenceStage::Failed(why) = stage else {
        panic!("nothing to export: {stage:?}");
    };
    assert!(why.contains("Set a bookmark"), "{why}");
    assert!(!destination.exists());
}

#[test]
fn an_existing_folder_is_refused_and_left_as_it_is() {
    let mut bench = Bench::showing(LOG);
    bookmark_lines(&mut bench, &[1]);
    let destination = bench.folder.join("taken");
    must(fs::create_dir(&destination));
    must(fs::write(destination.join("mine.txt"), "keep"));
    let (_, stage) = export(&mut bench, "taken");
    let EvidenceStage::Failed(why) = stage else {
        panic!("an existing folder: {stage:?}");
    };
    assert!(why.contains("already exists"), "{why}");
    let left: Vec<_> = must(fs::read_dir(&destination)).collect();
    assert_eq!(left.len(), 1);
    assert_eq!(must(fs::read(destination.join("mine.txt"))), b"keep");
}

#[test]
fn lines_appended_later_change_no_bookmarked_record() {
    let mut bench = Bench::showing(LOG);
    bookmark_lines(&mut bench, &[4]);
    bench.append("app.log", "fifth\r\n");
    bench.wait("the new line", |bench| {
        bench.view().is_some_and(|view| view.now.line_count == 5)
    });
    assert_eq!(bench.bench().evidence_pick().records, 1);
    let (destination, stage) = export(&mut bench, "evidence");
    assert!(
        matches!(stage, EvidenceStage::Exported { records: 1, .. }),
        "{stage:?}"
    );
    assert_eq!(
        must(fs::read(destination.join("records.raw"))),
        line_of(4).1.as_bytes()
    );
}

#[test]
fn bookmarks_of_a_rotated_file_are_left_out_and_said_so() {
    let mut bench = Bench::showing(LOG);
    bookmark_lines(&mut bench, &[1, 2]);
    let log = bench.folder.join("app.log");
    rotate(&log, "another file\r\n");
    bench.wait("the rotation", |bench| {
        bench.listed_bookmarks().iter().all(|one| one.stale)
    });
    assert_eq!(
        bench.bench().evidence_pick(),
        EvidencePick {
            records: 0,
            files: 0,
            left_out: 2
        }
    );
    let (destination, stage) = export(&mut bench, "evidence");
    let EvidenceStage::Failed(why) = stage else {
        panic!("only stale bookmarks: {stage:?}");
    };
    assert!(why.contains("2 bookmarks are stale or unverified"), "{why}");
    assert!(!destination.exists());
}

#[test]
fn only_the_current_bookmarks_of_several_files_are_exported() {
    let mut bench = Bench::showing(LOG);
    bookmark_lines(&mut bench, &[2]);
    let other: TabId = bench.open("other.log", "other one\r\nother two\r\n");
    bench.bench().session_mut().activate(other);
    bench.settle();
    bench.bench().toggle_line(ByteOffset::new(11));
    assert_eq!(bench.bench().take_bookmark_notice(), None);
    assert_eq!(
        bench.bench().evidence_pick(),
        EvidencePick {
            records: 2,
            files: 2,
            left_out: 0
        }
    );
    let (destination, stage) = export(&mut bench, "evidence");
    assert!(
        matches!(stage, EvidenceStage::Exported { records: 2, .. }),
        "{stage:?}"
    );
    let records = must(fs::read_to_string(destination.join("records.raw")));
    assert_eq!(records, "second, a bit longer\nother two");
}

#[test]
fn a_closed_file_takes_its_bookmarks_out_of_the_export() {
    let mut bench = Bench::showing(LOG);
    bookmark_lines(&mut bench, &[1]);
    let other = bench.open("other.log", "other one\r\n");
    bench.bench().session_mut().activate(other);
    bench.settle();
    bench.bench().toggle_line(ByteOffset::new(0));
    let first = some(bench.bench().session().tabs().first().map(|tab| tab.id()));
    bench.bench().session_mut().close(first);
    bench.wait("the closed file", |bench| {
        bench.evidence_pick().records == 1
    });
    let (destination, stage) = export(&mut bench, "evidence");
    assert!(
        matches!(stage, EvidenceStage::Exported { records: 1, .. }),
        "{stage:?}"
    );
    assert_eq!(
        must(fs::read(destination.join("records.raw"))),
        b"other one"
    );
}

#[test]
fn a_cancelled_export_is_said_and_no_late_answer_replaces_the_next() {
    let mut bench = Bench::showing(LOG);
    bookmark_lines(&mut bench, &[1]);
    let first = bench.folder.join("first");
    bench
        .bench()
        .export_bookmarks(first.clone(), EvidenceChoice::Raw);
    bench.bench().cancel_evidence_export();
    let status = some(bench.bench().evidence_export());
    assert_eq!(status.stage(), &EvidenceStage::Cancelled);
    // The task may have finished before it saw the cancellation; its answer
    // still never comes back. It is quick, so half a second is plenty.
    let started = std::time::Instant::now();
    let complete = |folder: &Path| {
        fs::read_to_string(folder.join("manifest.jsonl"))
            .is_ok_and(|text| text.contains("\"complete\""))
    };
    while !complete(&first) && started.elapsed() < std::time::Duration::from_millis(500) {
        bench.frame();
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    for _ in 0..20 {
        bench.frame();
    }
    assert_eq!(
        some(bench.bench().evidence_export()).stage(),
        &EvidenceStage::Cancelled
    );
    // Cancelling what has ended changes nothing.
    bench.bench().cancel_evidence_export();
    assert_eq!(
        some(bench.bench().evidence_export()).stage(),
        &EvidenceStage::Cancelled
    );

    let (second, stage) = export(&mut bench, "second");
    assert!(
        matches!(stage, EvidenceStage::Exported { records: 1, .. }),
        "{stage:?}"
    );
    for _ in 0..20 {
        bench.frame();
    }
    let status = some(bench.bench().evidence_export());
    assert_eq!(status.destination(), second.as_path());
    assert!(matches!(status.stage(), EvidenceStage::Exported { .. }));
}

#[test]
fn no_second_export_starts_while_one_runs() {
    let mut bench = Bench::showing(LOG);
    bookmark_lines(&mut bench, &[1]);
    let first = bench.folder.join("first");
    let second = bench.folder.join("second");
    bench
        .bench()
        .export_bookmarks(first.clone(), EvidenceChoice::Raw);
    // The stage is set at once; the task cannot have answered before a poll.
    assert_eq!(
        some(bench.bench().evidence_export()).stage(),
        &EvidenceStage::Exporting
    );
    bench
        .bench()
        .export_bookmarks(second.clone(), EvidenceChoice::Raw);
    let stage = wait_for_export(&mut bench);
    assert!(matches!(stage, EvidenceStage::Exported { .. }), "{stage:?}");
    assert_eq!(
        some(bench.bench().evidence_export()).destination(),
        first.as_path()
    );
    assert!(!second.exists());
}

#[test]
fn a_bookmarked_line_that_is_gone_stops_the_export_before_anything_is_written() {
    let mut bench = Bench::showing(LOG);
    bookmark_lines(&mut bench, &[1]);
    // A bookmark of a line that the file does not have, as a restored
    // investigation could hold.
    let view = some(bench.bench().view());
    let (source, generation) = (view.source.id(), view.rows.generation());
    let missing = logsy_app::LinePosition {
        source,
        generation,
        line: 40,
        offset: ByteOffset::new(900),
    };
    must(bench.bench().session_mut().bookmarks_mut().toggle(missing));
    assert!(
        bench
            .bench()
            .listed_bookmarks()
            .iter()
            .any(|one| one.marked == Marked::Line(missing) && !one.stale)
    );
    let (destination, stage) = export(&mut bench, "evidence");
    let EvidenceStage::Failed(why) = stage else {
        panic!("a line that is gone: {stage:?}");
    };
    assert!(
        why.contains("bookmarked line 40: the file no longer has it"),
        "{why}"
    );
    assert!(!destination.exists());
}

#[test]
fn a_bookmarked_line_found_elsewhere_than_where_it_was_set_is_refused() {
    let mut bench = Bench::showing(LOG);
    let view = some(bench.bench().view());
    let (source, generation) = (view.source.id(), view.rows.generation());
    // Line 2 with the offset of line 1, as a restored investigation could
    // hold it.
    let moved = logsy_app::LinePosition {
        source,
        generation,
        line: 2,
        offset: ByteOffset::new(0),
    };
    must(bench.bench().session_mut().bookmarks_mut().toggle(moved));
    let (destination, stage) = export(&mut bench, "evidence");
    let EvidenceStage::Failed(why) = stage else {
        panic!("a line elsewhere: {stage:?}");
    };
    assert!(
        why.contains("bookmarked line 2: the file no longer has it"),
        "{why}"
    );
    assert!(!destination.exists());
}
