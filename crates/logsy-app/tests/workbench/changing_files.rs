//! Files that grow, rotate or close during and after a search.

use std::fs;

use logsy_app::Step::Next;
use logsy_app::{SearchStage, StepNotice};

use crate::support::{Bench, active, lines, must, rotate, slowly, some, word};

#[test]
fn what_is_written_later_is_not_searched_and_the_results_still_hold() {
    let mut bench = Bench::showing(lines(100, |line| line == 50));
    bench.search("hit");
    let before = bench.totals();
    assert_eq!(before.searched_bytes, before.total_bytes);
    bench.append("app.log", "a new hit\n");
    bench.wait("the new line", |bench| {
        let view = bench.view();
        view.is_some_and(|view| view.now.source_len > before.total_bytes)
    });
    assert_eq!(bench.totals(), before);
    assert!(!bench.active().is_stale());
    assert_eq!(bench.step(Next), Some(50));
    assert_eq!(bench.active().notice(), Some(StepNotice::WentOnFromStart));
    bench.search("hit");
    assert_eq!(bench.totals().found, 2);
}

#[test]
fn after_a_rotation_the_results_are_stale_and_nothing_goes_there() {
    let mut bench = Bench::showing(lines(1_000, |line| line % 100 == 0));
    bench.search("hit");
    bench.bench().read_results(0..5);
    bench.wait("texts", |bench| !active(bench).is_reading_texts());
    let path = bench.folder.join("app.log");
    rotate(&path, lines(2_000, |line| line % 100 == 0));
    bench.wait("the new file", |bench| active(bench).is_stale());
    bench.settle();
    let view = some(bench.bench().view());
    assert!(view.search.is_none(), "nothing is marked in the new file");

    let top = bench.top_line();
    let current = bench.active().current();
    assert_eq!(bench.step(Next), Some(100));
    assert_eq!(bench.active().notice(), Some(StepNotice::Stale));
    bench.bench().go_to_result(3);
    assert_eq!(bench.active().notice(), Some(StepNotice::Stale));
    assert_eq!(bench.active().current(), current);
    assert_eq!(bench.top_line(), top);

    assert_eq!(bench.totals().found, 10, "they can still be read");
    assert!(bench.active().text(2).is_some());
    bench.bench().read_results(5..8);
    assert!(
        !bench.active().is_reading_texts(),
        "nothing is read of a file that may be another one"
    );
    bench.search("hit");
    assert_eq!(bench.totals().found, 20);
    assert!(!bench.active().is_stale());
}

#[test]
fn a_rotation_ends_the_search_that_runs() {
    let mut bench = Bench::showing_with(slowly(), lines(400_000, |line| line == 1));
    bench.start(word("hit"));
    bench.wait("a match", |bench| active(bench).totals().found > 0);
    let path = bench.folder.join("app.log");
    rotate(&path, "new\n");
    bench.wait("the new file", |bench| active(bench).is_stale());
    assert_eq!(bench.active().stage(), &SearchStage::Stopped);
    let searched = bench.totals().searched_bytes;
    assert!(searched < bench.totals().total_bytes);
}

#[test]
fn a_truncated_file_makes_the_results_stale() {
    let mut bench = Bench::showing(lines(1_000, |line| line % 100 == 0));
    bench.search("hit");
    must(fs::write(bench.folder.join("app.log"), "new\n"));
    bench.wait("the truncation", |bench| active(bench).is_stale());
    assert_eq!(bench.step(Next), Some(100));
    assert_eq!(bench.active().notice(), Some(StepNotice::Stale));
}

#[test]
fn closing_the_tab_ends_its_search_and_releases_the_file() {
    // To its end, this search would take longer than a test waits.
    let mut bench = Bench::showing_with(slowly(), "line\n".repeat(16_000_000));
    bench.start(word("nowhere"));
    for _ in 0..3 {
        bench.frame();
    }
    let tab = some(bench.bench().session().active());
    bench.bench().session_mut().close(tab);
    bench.frame();
    assert!(bench.bench().active_search().is_none());
    // Windows refuses to rename a folder with an open file in it.
    let folder = bench.folder.clone();
    let moved = folder.with_extension("moved");
    bench.wait("the file is closed", |_| {
        fs::rename(&folder, &moved).is_ok()
    });
    must(fs::rename(&moved, &folder));
}
