//! Bookmarks of the files that are shown, without a window.

use std::fs;

use logsy_app::Step::{Next, Previous};
use logsy_app::{
    BookmarkError, BookmarkLimit, BookmarkNotice, Bookmarks, LineStart, Marked, RowSlot, TabId,
};
use logsy_model::ByteOffset;

use crate::support::{Bench, lines, must, rotate, some};

/// 1,000 lines, each with its number.
fn bench() -> Bench {
    Bench::showing(lines(1_000, |_| false))
}

fn start_of(line: usize) -> ByteOffset {
    ByteOffset::new(lines(line - 1, |_| false).len() as u64)
}

/// Scrolls to `line` and marks it, as a click does.
fn click(bench: &mut Bench, line: usize) {
    let mut view = some(bench.bench().view());
    view.rows.to_offset(start_of(line));
    view.moved(false);
    bench.settle();
    // A new file may not be indexed up to there yet.
    bench.wait("the number of the line", |bench| {
        let view = bench.view();
        view.is_some_and(|view| view.rows.top().line.is_some())
    });
    some(bench.bench().view()).select(start_of(line), start_of(line));
}

/// Sets bookmarks on `lines`, one after the other.
fn set(bench: &mut Bench, lines: &[usize]) {
    for line in lines {
        click(bench, *line);
        bench.bench().toggle_marked_line();
        assert_eq!(bench.bench().take_bookmark_notice(), None);
    }
}

/// The listed bookmarks: their lines, and whether they are stale.
fn listed(bench: &mut Bench) -> Vec<(u64, bool)> {
    let listed = bench.bench().listed_bookmarks();
    listed
        .iter()
        .map(|one| (one.bookmark.line, one.stale))
        .collect()
}

fn marked(bench: &mut Bench) -> Vec<Marked> {
    let listed = bench.bench().listed_bookmarks();
    listed.iter().map(|one| one.marked).collect()
}

/// The line that is marked as the user's place, if its row is there.
fn place(bench: &mut Bench) -> Option<u64> {
    bench.settle();
    let view = some(bench.bench().view());
    let caret = some(view.selection()).active();
    let window = view.rows.window();
    window.iter().find_map(|slot| match slot {
        RowSlot::Read { row, line } if row.start() == caret => *line,
        _ => None,
    })
}

#[test]
fn the_marked_line_gets_a_bookmark_and_loses_it() {
    let mut bench = bench();
    set(&mut bench, &[500, 20]);
    assert_eq!(listed(&mut bench), [(20, false), (500, false)]);
    let view = some(bench.bench().view());
    let (source, generation) = (view.source.id(), view.rows.generation());
    let bookmark = bench.bench().listed_bookmarks()[1].bookmark;
    assert_eq!((bookmark.source, bookmark.generation), (source, generation));
    assert_eq!(bookmark.offset, start_of(500));
    set(&mut bench, &[500]);
    assert_eq!(listed(&mut bench), [(20, false)]);
}

#[test]
fn a_place_inside_a_line_counts_for_the_line() {
    let mut bench = bench();
    let inside = ByteOffset::new(start_of(3).get() + 2);
    some(bench.bench().view()).select(start_of(1), inside);
    bench.bench().toggle_marked_line();
    assert_eq!(listed(&mut bench), [(3, false)]);
}

#[test]
fn without_a_marked_line_nothing_is_set() {
    let mut bench = bench();
    bench.bench().toggle_marked_line();
    let notice = bench.bench().take_bookmark_notice();
    assert_eq!(notice, Some(BookmarkNotice::NoLineMarked));
    assert_eq!(bench.bench().take_bookmark_notice(), None, "said once");
    // A marked line far away is not guessed either.
    click(&mut bench, 500);
    let mut view = some(bench.bench().view());
    view.rows.to_start();
    view.rows.release();
    view.moved(false);
    bench.settle();
    bench.bench().toggle_marked_line();
    let notice = bench.bench().take_bookmark_notice();
    assert_eq!(notice, Some(BookmarkNotice::NumberUnknown));
    assert!(listed(&mut bench).is_empty());
}

/// The first row in view, and its number if it is known.
fn first_row(bench: &mut Bench) -> (ByteOffset, Option<u64>) {
    let view = some(bench.bench().view());
    let window = view.rows.window();
    match window.first() {
        Some(RowSlot::Read { row, line }) => (row.start(), *line),
        _ => panic!("the rows are not there"),
    }
}

#[test]
fn a_line_whose_number_is_not_known_yet_gets_no_bookmark() {
    let contents = "x\n".repeat(60_000_000);
    let path = {
        let bench = Bench::with(Default::default());
        let path = bench.folder.with_extension("log");
        must(fs::write(&path, &contents));
        path
    };
    let mut bench = Bench::with(Default::default());
    let moved = bench.folder.join("app.log");
    must(fs::rename(&path, &moved));
    must(bench.bench().session_mut().open(&moved));
    let at_the_end = |bench: &mut Bench| {
        // A new tab shows the end long before that is indexed.
        bench.wait("the last rows", |bench| {
            bench
                .view()
                .is_some_and(|view| !view.rows.is_waiting() && view.rows.kept().0 > 0)
        });
        let (start, line) = first_row(bench);
        assert_eq!(line, None, "the file is too small for this test");
        bench.bench().toggle_line(start);
        start
    };
    let start = at_the_end(&mut bench);
    let notice = bench.bench().take_bookmark_notice();
    assert_eq!(notice, Some(BookmarkNotice::NumberUnknown));
    assert!(listed(&mut bench).is_empty());
    bench.bench().step_bookmark(Next);
    let notice = bench.bench().take_bookmark_notice();
    assert_eq!(notice, Some(BookmarkNotice::NumberUnknown));

    let is_indexed = |bench: &mut logsy_app::Workbench| {
        bench
            .view()
            .is_some_and(|view| view.now.indexed_bytes == view.now.source_len)
    };
    bench.wait("the index", is_indexed);
    bench.settle();
    bench.bench().toggle_line(start);
    assert_eq!(bench.bench().take_bookmark_notice(), None);
    let line = contents.len() as u64 / 2 - crate::support::ROWS as u64 + 1;
    assert_eq!(listed(&mut bench), [(line, false)]);

    // Opened again, the file is indexed again. A bookmark that is there can be
    // removed without its line's number.
    let tab = some(bench.bench().session().active());
    bench.bench().session_mut().close(tab);
    bench.frame();
    must(bench.bench().session_mut().reopen_closed());
    at_the_end(&mut bench);
    assert_eq!(bench.bench().take_bookmark_notice(), None);
    assert!(listed(&mut bench).is_empty());
}

#[test]
fn steps_go_from_bookmark_to_bookmark_and_on_at_both_ends() {
    let mut bench = bench();
    set(&mut bench, &[100, 500, 900]);
    click(&mut bench, 300);
    let step = |bench: &mut Bench, way| {
        bench.bench().step_bookmark(way);
        (place(bench), bench.bench().take_bookmark_notice())
    };
    assert_eq!(step(&mut bench, Next), (Some(500), None));
    assert_eq!(step(&mut bench, Next), (Some(900), None));
    assert_eq!(
        step(&mut bench, Next),
        (Some(100), Some(BookmarkNotice::WentOnFromStart))
    );
    assert_eq!(
        step(&mut bench, Previous),
        (Some(900), Some(BookmarkNotice::WentOnFromEnd))
    );
    assert_eq!(step(&mut bench, Previous), (Some(500), None));
    assert!(!some(bench.bench().view()).follow.is_following());
}

#[test]
fn steps_do_not_wait_for_the_rows() {
    let mut bench = bench();
    set(&mut bench, &[100, 500, 900]);
    click(&mut bench, 1);
    for _ in 0..3 {
        bench.bench().step_bookmark(Next);
    }
    assert_eq!(place(&mut bench), Some(900));
}

#[test]
fn without_a_marked_line_in_view_a_step_starts_at_the_first_row() {
    let mut bench = bench();
    set(&mut bench, &[100, 500, 900]);
    let scroll = |bench: &mut Bench, line| {
        let mut view = some(bench.bench().view());
        view.rows.to_offset(start_of(line));
        view.moved(false);
        bench.settle();
    };
    for (way, expected) in [(Next, 500), (Previous, 100)] {
        // The marked line is 900, far away.
        click(&mut bench, 901);
        scroll(&mut bench, 500);
        bench.bench().step_bookmark(way);
        assert_eq!(place(&mut bench), Some(expected), "{way:?}");
    }
}

#[test]
fn a_file_without_bookmarks_says_so() {
    let mut bench = bench();
    bench.bench().step_bookmark(Next);
    let notice = bench.bench().take_bookmark_notice();
    assert_eq!(notice, Some(BookmarkNotice::NoneInFile));
}

#[test]
fn after_a_rotation_bookmarks_are_stale_and_nothing_goes_there() {
    let mut bench = bench();
    set(&mut bench, &[100, 500]);
    let old = marked(&mut bench);
    bench.bench().read_bookmarks(&old[..1], &old);
    bench.wait("texts", |bench| !bench.is_reading_bookmarks());
    let path = bench.folder.join("app.log");
    rotate(&path, lines(2_000, |_| false));
    bench.wait("the new file", |bench| {
        bench.listed_bookmarks().iter().all(|one| one.stale)
    });
    bench.settle();
    assert_eq!(listed(&mut bench), [(100, true), (500, true)]);
    let top = bench.top_line();
    bench.bench().go_to_bookmark(old[1]);
    bench.frame();
    let notice = bench.bench().take_bookmark_notice();
    assert_eq!(notice, Some(BookmarkNotice::Stale));
    assert_eq!(bench.top_line(), top);
    bench.bench().step_bookmark(Next);
    let notice = bench.bench().take_bookmark_notice();
    assert_eq!(notice, Some(BookmarkNotice::NoneInFile));
    bench.bench().toggle_marked_line();
    let notice = bench.bench().take_bookmark_notice();
    assert_eq!(
        notice,
        Some(BookmarkNotice::NoLineMarked),
        "of the old file"
    );
    bench.bench().read_bookmarks(&old, &[]);
    assert!(!bench.bench().is_reading_bookmarks(), "there is no text");

    // The same line of the new file is another one.
    set(&mut bench, &[100]);
    let now = listed(&mut bench);
    assert_eq!(now, [(100, true), (500, true), (100, false)]);
    let all = marked(&mut bench);
    bench.bench().read_bookmarks(&all, &all);
    bench.wait("texts", |bench| !bench.is_reading_bookmarks());
    let new = some(bench.bench().bookmark_text(all[2])).clone();
    assert_eq!(must(new).text, "line 100");
    bench.bench().remove_bookmark(old[0]);
    assert_eq!(listed(&mut bench), [(500, true), (100, false)]);
}

#[test]
fn a_bookmark_of_another_file_shows_its_tab() {
    let mut bench = Bench::with(Default::default());
    let a: TabId = bench.open("a.log", lines(1_000, |_| false));
    let b = bench.open("b.log", lines(1_000, |_| false));
    bench.bench().session_mut().activate(a);
    bench.settle();
    set(&mut bench, &[700]);
    bench.bench().session_mut().activate(b);
    bench.settle();
    set(&mut bench, &[300]);
    assert_eq!(listed(&mut bench), [(700, false), (300, false)]);
    let first = marked(&mut bench)[0];
    bench.bench().go_to_bookmark(first);
    bench.frame();
    assert_eq!(bench.bench().session().active(), Some(a));
    assert_eq!(place(&mut bench), Some(700));
    // A step stays in the file that is shown.
    bench.bench().step_bookmark(Next);
    assert_eq!(place(&mut bench), Some(700));
    // The user who shows another tab in between is not pulled back.
    bench.bench().session_mut().activate(b);
    bench.settle();
    click(&mut bench, 10);
    bench.bench().session_mut().activate(a);
    bench.settle();
    let second = marked(&mut bench)[1];
    bench.bench().go_to_bookmark(second);
    bench.bench().session_mut().activate(a);
    bench.settle();
    bench.bench().session_mut().activate(b);
    bench.settle();
    let view = some(bench.bench().view());
    assert_eq!(view.selection().map(|at| at.active()), Some(start_of(10)));
}

#[test]
fn of_two_tabs_on_a_file_the_shown_one_goes_there() {
    let mut bench = bench();
    set(&mut bench, &[700]);
    let first = some(bench.bench().session().active());
    let second = some(must(bench.bench().session_mut().another_tab(first)));
    bench.settle();
    let bookmark = marked(&mut bench)[0];
    bench.bench().go_to_bookmark(bookmark);
    bench.frame();
    assert_eq!(bench.bench().session().active(), Some(second));
    assert_eq!(place(&mut bench), Some(700));
}

#[test]
fn going_to_a_bookmark_pauses_following() {
    let mut bench = bench();
    set(&mut bench, &[995]);
    click(&mut bench, 1);
    some(bench.bench().view()).resume();
    bench.settle();
    bench.bench().step_bookmark(Previous);
    bench.settle();
    assert!(!some(bench.bench().view()).follow.is_following());
}

#[test]
fn bookmarks_of_a_closed_file_are_not_listed_and_come_back_with_it() {
    let mut bench = bench();
    set(&mut bench, &[5]);
    let tab = some(bench.bench().session().active());
    bench.bench().session_mut().close(tab);
    bench.frame();
    assert!(listed(&mut bench).is_empty());
    // Until the closed file is remembered, it would count as another one.
    bench.wait("the evidence", |bench| {
        let history = bench.session().history();
        !history
            .iter()
            .any(|entry| entry.state == logsy_app::SourceState::Closed { evidence: None })
    });
    must(bench.bench().session_mut().reopen_closed());
    bench.wait("the file", |bench| bench.view().is_some());
    assert_eq!(listed(&mut bench), [(5, false)]);
}

#[test]
fn a_full_list_is_said() {
    let mut bench = Bench::with(Default::default());
    let limit = must(BookmarkLimit::new(2));
    *bench.bench().session_mut().bookmarks_mut() = Bookmarks::new(limit);
    bench.open("app.log", lines(100, |_| false));
    set(&mut bench, &[1, 2]);
    click(&mut bench, 3);
    bench.bench().toggle_marked_line();
    let full = BookmarkNotice::Refused(BookmarkError::TooMany { max: 2 });
    assert_eq!(bench.bench().take_bookmark_notice(), Some(full));
    assert_eq!(listed(&mut bench).len(), 2);
}

#[test]
fn the_list_has_the_text_of_each_line() {
    let long = "ä".repeat(2_000);
    let text = format!("\u{feff}first\r\n\r\n{long}\r\nlast");
    for utf_16 in [false, true] {
        let bytes: Vec<u8> = if utf_16 {
            text.encode_utf16().flat_map(u16::to_le_bytes).collect()
        } else {
            text.as_bytes().to_vec()
        };
        let mut bench = Bench::showing(bytes);
        let starts: Vec<ByteOffset> = some(bench.bench().view())
            .rows
            .window()
            .iter()
            .filter_map(|slot| match slot {
                RowSlot::Read { row, .. } => Some(row.start()),
                RowSlot::Waiting => None,
            })
            .collect();
        for start in starts {
            bench.bench().toggle_line(start);
        }
        let all = marked(&mut bench);
        bench.bench().read_bookmarks(&all, &all);
        bench.wait("texts", |bench| !bench.is_reading_bookmarks());
        let texts: Vec<LineStart> = all
            .iter()
            .map(|one| must(some(bench.bench().bookmark_text(*one)).clone()))
            .collect();
        let shown: Vec<_> = texts
            .iter()
            .map(|text| (text.text.as_str(), text.is_cut_off))
            .collect();
        assert_eq!(shown[0], ("first", false));
        assert_eq!(shown[1], ("", false));
        assert!(shown[2].1 && shown[2].0.starts_with("ää"));
        assert!(shown[2].0.len() <= 1_024);
        assert_eq!(shown[3], ("last", false));
        bench.bench().read_bookmarks(&all, &all);
        assert!(!bench.bench().is_reading_bookmarks(), "they are there");
    }
}
