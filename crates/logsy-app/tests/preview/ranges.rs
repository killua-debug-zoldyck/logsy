//! Previews from the marked line.

use logsy_app::{PreviewFrom, Selection, TabPlace};
use logsy_model::{ByteOffset, FileGeneration, SourceId};

use crate::support::{Bench, must, some};
use crate::viewing::{PROFILE, failure, lines, preview, report, with_profile};

/// Puts the mark of the source's first tab at byte `at`.
fn mark(bench: &mut Bench, source: SourceId, at: u64) {
    let session = bench.bench().session();
    let tab = some(
        session
            .tabs()
            .iter()
            .find(|tab| tab.source() == Some(source)),
    )
    .id();
    let generation = some(session.source(source).and_then(|one| one.file())).generation;
    let at = ByteOffset::new(at);
    let selection = Selection::new(source, generation, at, at);
    let tab = some(bench.bench().session_mut().source_tab_mut(tab));
    match tab.place_mut() {
        TabPlace::Ready {
            selection: place, ..
        } => *place = Some(selection),
        TabPlace::Pending(_) => panic!("not open"),
    }
}

const LINES: &str = "10 INFO a\n20 INFO b\n30 INFO c\n";

#[test]
fn from_the_marked_line_starts_at_that_line_and_numbers_it() {
    let mut bench = Bench::new();
    let source = bench.log("app.log", LINES, Default::default());
    mark(&mut bench, source, 10);
    preview(
        &mut bench,
        source,
        &with_profile(PROFILE),
        PreviewFrom::Marked,
    );
    let report = report(&mut bench);
    assert_eq!(report.from_line, Some(2));
    assert_eq!(lines(&report), ["20 INFO b", "30 INFO c"]);
    assert_eq!(report.preview.records[0].event.lines().first(), 2);
}

#[test]
fn from_a_mark_inside_a_line_starts_at_its_first_byte() {
    let mut bench = Bench::new();
    let source = bench.log("app.log", LINES, Default::default());
    mark(&mut bench, source, 24);
    preview(
        &mut bench,
        source,
        &with_profile(PROFILE),
        PreviewFrom::Marked,
    );
    let report = report(&mut bench);
    assert_eq!(report.from_line, Some(3));
    assert_eq!(lines(&report), ["30 INFO c"]);
}

#[test]
fn without_a_mark_it_says_so() {
    let mut bench = Bench::new();
    let source = bench.log("app.log", LINES, Default::default());
    assert_eq!(bench.bench().marked_line(source), None);
    preview(
        &mut bench,
        source,
        &with_profile(PROFILE),
        PreviewFrom::Marked,
    );
    assert_eq!(failure(&mut bench), "no line of this file is marked");
}

#[test]
fn a_mark_past_the_end_says_so() {
    let mut bench = Bench::new();
    let source = bench.log("app.log", LINES, Default::default());
    mark(&mut bench, source, 30);
    preview(
        &mut bench,
        source,
        &with_profile(PROFILE),
        PreviewFrom::Marked,
    );
    assert_eq!(
        failure(&mut bench),
        "the marked place is past the end of the file"
    );
}

#[test]
fn a_mark_of_an_old_generation_is_refused() {
    let mut bench = Bench::new();
    let source = bench.log("app.log", LINES, Default::default());
    mark(&mut bench, source, 10);
    let kept = some(bench.bench().marked_line(source));
    must(std::fs::rename(
        bench.folder.join("app.log"),
        bench.folder.join("app.old"),
    ));
    bench.write("app.log", "40 INFO d\n");
    let before = kept.generation();
    bench.wait("the new file", |bench| {
        let file = bench.session().source(source).and_then(|one| one.file());
        file.is_some_and(|file| file.generation > before)
    });
    // A mark that survives the change is of the old file.
    let tab = bench.bench().session().tabs()[0].id();
    if let Some(TabPlace::Ready { selection, .. }) = bench
        .bench()
        .session_mut()
        .source_tab_mut(tab)
        .map(|tab| tab.place_mut())
    {
        *selection = Some(kept);
    }
    preview(
        &mut bench,
        source,
        &with_profile(PROFILE),
        PreviewFrom::Marked,
    );
    let why = failure(&mut bench);
    assert!(why.contains("rotated, truncated or replaced"), "{why}");
}

#[test]
fn the_mark_of_the_tab_shown_last_counts() {
    let mut bench = Bench::new();
    let source = bench.log("app.log", LINES, Default::default());
    mark(&mut bench, source, 0);
    let first = bench.bench().session().tabs()[0].id();
    let second = some(must(bench.bench().session_mut().another_tab(first)));
    bench.settle();
    let generation = some(bench.bench().marked_line(source)).generation();
    let selection = Selection::new(source, generation, ByteOffset::new(20), ByteOffset::new(20));
    let session = bench.bench().session_mut();
    session.activate(second);
    bench.frame();
    let session = bench.bench().session_mut();
    if let Some(TabPlace::Ready {
        selection: place, ..
    }) = session.source_tab_mut(second).map(|tab| tab.place_mut())
    {
        *place = Some(selection);
    }
    assert_eq!(bench.bench().marked_line(source), Some(selection));
    bench.bench().session_mut().activate(first);
    bench.frame();
    // The tab that was shown last still counts when another kind is shown.
    must(bench.bench().session_mut().open_timeline());
    bench.frame();
    let mine = some(bench.bench().marked_line(source));
    assert_eq!(mine.active(), ByteOffset::new(0));
}

#[test]
fn a_tab_without_a_mark_is_passed_over() {
    let mut bench = Bench::new();
    let source = bench.log("app.log", LINES, Default::default());
    mark(&mut bench, source, 10);
    let first = bench.bench().session().tabs()[0].id();
    let second = some(must(bench.bench().session_mut().another_tab(first)));
    bench.frame();
    let session = bench.bench().session_mut();
    if let Some(TabPlace::Ready { selection, .. }) =
        session.source_tab_mut(second).map(|tab| tab.place_mut())
    {
        *selection = None;
    }
    let found = some(bench.bench().marked_line(source));
    assert_eq!(found.active(), ByteOffset::new(10));
}

#[test]
fn a_mark_of_the_file_as_it_is_now_goes_before_an_older_one() {
    let mut bench = Bench::new();
    let source = bench.log("app.log", LINES, Default::default());
    mark(&mut bench, source, 10);
    let first = bench.bench().session().tabs()[0].id();
    let second = some(must(bench.bench().session_mut().another_tab(first)));
    bench.frame();
    // The tab shown last holds a mark of a file that was replaced.
    let session = bench.bench().session_mut();
    let generation = some(session.source(source).and_then(|one| one.file())).generation;
    let old = FileGeneration::from_raw(generation.get() + 1);
    let at = ByteOffset::new(20);
    if let Some(TabPlace::Ready { selection, .. }) =
        session.source_tab_mut(second).map(|tab| tab.place_mut())
    {
        *selection = Some(Selection::new(source, old, at, at));
    }
    let found = some(bench.bench().marked_line(source));
    assert_eq!(found.active(), ByteOffset::new(10));
}
