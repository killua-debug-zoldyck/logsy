//! What is marked in the rows of the log.

use logsy_app::{ActiveSearch, RowSlot, SearchLimits, SearchStage, Workbench};
use logsy_search::ResultCap;

use crate::support::{Bench, ROWS, active, lines, must, slowly, some, word};

/// The marks in each row in view, as a window asks for them.
fn marks(workbench: &mut Workbench) -> Vec<Vec<(usize, usize)>> {
    let view = some(workbench.view());
    let search = some(view.search);
    let window = view.rows.window();
    while search.mark_rows(&window) {}
    let rows = window.iter().map(|slot| match slot {
        RowSlot::Read { row, .. } => search
            .marks_in(row)
            .iter()
            .map(|range| (range.start, range.end))
            .collect(),
        RowSlot::Waiting => panic!("a row is missing"),
    });
    rows.collect()
}

#[test]
fn every_match_in_view_is_marked() {
    let mut bench = Bench::showing("ä hit\nnothing\r\nhithit hit\r\n");
    bench.search("hit");
    // Matches that touch are one mark.
    assert_eq!(
        marks(bench.bench()),
        [vec![(3, 6)], vec![], vec![(0, 6), (7, 10)]]
    );
    bench.search("nothing");
    assert_eq!(marks(bench.bench()), [vec![], vec![(0, 7)], vec![]]);
}

#[test]
fn rows_are_marked_before_the_search_has_been_there_and_beyond_the_cap() {
    let limits = SearchLimits {
        cap: must(ResultCap::new(1)),
        ..slowly()
    };
    let mut bench = Bench::showing_with(limits, lines(400_000, |_| true));
    bench.start(word("hit"));
    bench.wait("the pattern", |bench| active(bench).totals().found > 0);
    let mut view = some(bench.bench().view());
    view.rows.to_end();
    view.moved(false);
    bench.settle();
    assert_eq!(bench.active().stage(), &SearchStage::Running);
    let marks = marks(bench.bench());
    assert_eq!(marks.len(), ROWS);
    assert!(marks.iter().all(|marks| marks.len() == 1), "{marks:?}");
}

#[test]
fn a_line_that_grew_is_looked_through_again() {
    let mut bench = Bench::showing("a hit\nb");
    bench.search("hit");
    assert!(marks(bench.bench())[1].is_empty());
    bench.append("app.log", " hit\n");
    bench.wait("the rest of the line", |bench| {
        bench.view().is_some_and(|view| {
            let window = view.rows.window();
            matches!(window.get(1), Some(RowSlot::Read { row, .. }) if row.text() == "b hit")
        })
    });
    assert_eq!(marks(bench.bench())[1], vec![(2, 5)]);
}

#[test]
fn one_frame_looks_through_a_bounded_amount_of_text() {
    let line = format!("{}hit\n", "x".repeat(16_000));
    let mut bench = Bench::showing(line.repeat(40));
    bench.search("hit");
    let view = some(bench.bench().view());
    let search = some(view.search);
    let window = view.rows.window();
    let marked = |search: &ActiveSearch| {
        let rows = window.iter().filter(|slot| match slot {
            RowSlot::Read { row, .. } => !search.marks_in(row).is_empty(),
            RowSlot::Waiting => false,
        });
        rows.count()
    };
    assert!(search.mark_rows(&window), "20 rows of 16 KB are too many");
    let first = marked(search);
    assert!((10..ROWS).contains(&first), "{first} rows");
    assert!(!search.mark_rows(&window));
    assert_eq!(marked(search), ROWS);
}
