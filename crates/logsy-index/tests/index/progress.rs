use std::ops::ControlFlow;

use logsy_index::{BuildOutcome, BuildProgress, LineIndex, build_index};

use crate::support::{TempDir, index_all, interval, must, reader, utf8};

#[test]
fn progress_is_reported_after_every_chunk_and_ends_at_the_length() {
    let dir = TempDir::new("progress");
    let (path, bytes, _) = dir.generated(log_gen::LineEnding::Lf, 100 * 1024, false);
    let reader = reader(&path);
    let mut index = LineIndex::new(interval(8), utf8());
    let mut reports: Vec<BuildProgress> = Vec::new();

    let outcome = must(
        build_index(&reader, &mut index, 4096, |progress| {
            reports.push(progress);
            ControlFlow::Continue(())
        }),
        "build",
    );

    assert_eq!(outcome, BuildOutcome::Complete);
    assert_eq!(reports.len(), bytes.len().div_ceil(4096));
    assert!(
        reports
            .windows(2)
            .all(|pair| pair[0].indexed_bytes < pair[1].indexed_bytes)
    );
    let last = reports.last().unwrap();
    assert_eq!(last.indexed_bytes, bytes.len() as u64);
    assert!(
        reports
            .iter()
            .all(|report| report.target_bytes == bytes.len() as u64)
    );
}

#[test]
fn stopping_keeps_a_usable_partial_index_that_resumes_to_the_same_result() {
    let dir = TempDir::new("resume");
    let (path, _, _) = dir.generated(log_gen::LineEnding::CrLf, 100 * 1024, true);
    let reader = reader(&path);
    let mut index = LineIndex::new(interval(8), utf8());
    let mut chunks = 0;

    let stopped = must(
        build_index(&reader, &mut index, 4096, |_| {
            chunks += 1;
            if chunks == 3 {
                ControlFlow::Break(())
            } else {
                ControlFlow::Continue(())
            }
        }),
        "first build",
    );
    assert_eq!(stopped, BuildOutcome::Stopped);
    assert_eq!(index.indexed_bytes(), 3 * 4096);

    let resumed = must(
        build_index(&reader, &mut index, 4096, |_| ControlFlow::Continue(())),
        "resume",
    );
    assert_eq!(resumed, BuildOutcome::Complete);
    assert_eq!(index, index_all(&reader, interval(8)));
}

#[test]
fn building_again_after_the_source_grew_indexes_only_the_new_bytes() {
    let dir = TempDir::new("grow");
    let path = dir.file("f.log", b"one\ntwo\n");
    let reader = reader(&path);
    let mut index = LineIndex::new(interval(1), utf8());
    must(
        build_index(&reader, &mut index, 4096, |_| ControlFlow::Continue(())),
        "first",
    );

    std::fs::write(&path, b"one\ntwo\nthree\n").unwrap();
    let mut reports = Vec::new();
    must(
        build_index(&reader, &mut index, 4096, |progress| {
            reports.push(progress.indexed_bytes);
            ControlFlow::Continue(())
        }),
        "second",
    );

    assert_eq!(index.line_count(), 3);
    assert_eq!(reports, vec![14]);
}
