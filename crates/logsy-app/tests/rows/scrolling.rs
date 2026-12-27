use logsy_app::RowSlot;
use logsy_model::ByteOffset;

use crate::support::{Viewer, lines, start_of};

fn shown(viewer: &mut Viewer) -> (String, String) {
    viewer.settled_lines()
}

fn at(first: u32, last: u32) -> (String, String) {
    (first.to_string(), last.to_string())
}

#[test]
fn a_few_rows_move_at_once_without_a_task() {
    let mut viewer = Viewer::indexed(&lines(100));
    viewer.settle();
    for (rows, first) in [(3, 4), (4, 8), (-5, 3), (-1, 2)] {
        viewer.view.scroll_rows(rows);
        assert_eq!(viewer.shown()[0], format!("{first} line {first}"));
        assert!(!viewer.shown().contains(&"...".to_owned()));
        viewer.settle();
    }
}

#[test]
fn the_window_stays_until_the_rows_of_the_new_place_are_there() {
    let mut viewer = Viewer::indexed(&lines(1_000));
    viewer.settle();
    let before = viewer.shown();
    for jump in [0, 1, 2] {
        match jump {
            0 => viewer.view.to_end(),
            1 => viewer.view.to_fraction(0.3),
            _ => viewer.view.scroll_rows(500),
        }
        assert_eq!(viewer.shown(), before);
    }
    viewer.settle();
    // The last one replaced the others.
    assert_eq!(viewer.shown()[0], "501 line 501");
}

#[test]
fn scrolls_that_wait_add_up() {
    let mut viewer = Viewer::indexed(&lines(1_000));
    viewer.settle();
    for _ in 0..5 {
        viewer.view.scroll_rows(100);
    }
    viewer.view.scroll_rows(-50);
    assert_eq!(shown(&mut viewer), at(451, 460));
}

#[test]
fn a_scroll_during_a_jump_starts_from_what_is_shown() {
    let mut viewer = Viewer::indexed(&lines(1_000));
    viewer.settle();
    viewer.view.to_end();
    viewer.view.scroll_rows(2);
    assert_eq!(shown(&mut viewer), at(3, 12));
}

#[test]
fn it_stops_at_the_first_line_and_at_the_last_one_at_the_bottom() {
    let mut viewer = Viewer::indexed(&lines(100));
    viewer.settle();
    viewer.view.scroll_rows(-3);
    assert_eq!(shown(&mut viewer), at(1, 10));
    viewer.view.scroll_rows(1_000_000);
    assert_eq!(shown(&mut viewer), at(91, 100));
    viewer.view.scroll_rows(1);
    assert_eq!(shown(&mut viewer), at(91, 100));
    viewer.view.scroll_rows(i64::MIN);
    assert_eq!(shown(&mut viewer), at(1, 10));
    viewer.view.scroll_rows(i64::MAX);
    viewer.view.scroll_rows(i64::MAX);
    assert_eq!(shown(&mut viewer), at(91, 100));
}

#[test]
fn a_page_keeps_one_row_in_view() {
    let mut viewer = Viewer::indexed(&lines(100));
    viewer.settle();
    viewer.view.scroll_pages(1);
    assert_eq!(shown(&mut viewer), at(10, 19));
    viewer.view.scroll_pages(2);
    assert_eq!(shown(&mut viewer), at(28, 37));
    viewer.view.scroll_pages(-1);
    assert_eq!(shown(&mut viewer), at(19, 28));
}

#[test]
fn to_the_start_and_to_the_end() {
    let mut viewer = Viewer::indexed(&lines(100));
    viewer.view.to_end();
    assert_eq!(shown(&mut viewer), at(91, 100));
    assert_eq!(viewer.view.fraction(), 1.0);
    viewer.view.to_start();
    assert_eq!(shown(&mut viewer), at(1, 10));
    assert_eq!(viewer.view.fraction(), 0.0);
}

#[test]
fn a_fraction_is_of_the_bytes_and_leads_back_to_itself() {
    // The first half of the lines is short, the second long.
    let mut contents = lines(500);
    let long = "x".repeat(200);
    (0..500).for_each(|_| contents.extend(format!("{long}\n").bytes()));
    let mut viewer = Viewer::indexed(&contents);
    viewer.settle();
    viewer.view.to_fraction(0.5);
    viewer.settle();
    let middle = viewer.view.top();
    let half = contents.len() as u64 / 2;
    assert!(middle.offset.get().abs_diff(half) < 2_200, "{middle:?}");
    assert!(middle.line > Some(700), "not the middle line: {middle:?}");

    for fraction in [0.1, 0.25, 0.75, 0.9] {
        viewer.view.to_fraction(fraction);
        viewer.settle();
        let there = viewer.view.top();
        viewer.view.to_fraction(viewer.view.fraction());
        viewer.settle();
        assert_eq!(viewer.view.top(), there, "{fraction}");
        assert!((viewer.view.fraction() - fraction).abs() < 0.01);
    }
    for (fraction, line) in [(-1.0, 1), (f64::NAN, 1), (0.0, 1), (1.0, 991), (9.0, 991)] {
        viewer.view.to_fraction(fraction);
        viewer.settle();
        assert_eq!(viewer.view.top().line, Some(line), "{fraction}");
    }
}

#[test]
fn an_offset_puts_its_line_at_the_top_unless_the_source_ends_before() {
    let contents = lines(100);
    let mut viewer = Viewer::indexed(&contents);
    let of_40 = start_of(&contents, 40);
    for inside in [of_40, of_40 + 3, start_of(&contents, 41) - 1] {
        viewer.view.to_offset(ByteOffset::new(inside));
        assert_eq!(shown(&mut viewer), at(40, 49), "byte {inside}");
    }
    let of_98 = start_of(&contents, 98);
    viewer.view.to_offset(ByteOffset::new(of_98));
    assert_eq!(shown(&mut viewer), at(91, 100), "98 is in the last window");
    viewer.view.to_offset(ByteOffset::new(u64::MAX));
    assert_eq!(shown(&mut viewer), at(91, 100));
}

#[test]
fn a_late_answer_does_not_move_the_window() {
    let mut viewer = Viewer::indexed(&lines(1_000));
    viewer.settle();
    viewer.view.to_end();
    let Some(late) = viewer.view.next_request() else {
        panic!("a jump needs rows");
    };
    viewer.view.to_start();
    viewer.settle();
    let answers = viewer.run(&late).unwrap_or_default();
    assert_eq!(answers.len(), 1);
    for answer in answers {
        viewer.view.accept(answer);
    }
    viewer.view.finished(&late, false);
    assert_eq!(shown(&mut viewer), at(1, 10));
}

#[test]
fn another_window_height_keeps_the_top() {
    let mut viewer = Viewer::indexed(&lines(100));
    viewer
        .view
        .to_offset(ByteOffset::new(start_of(&lines(100), 50)));
    viewer.settle();
    viewer.view.resize(20);
    assert_eq!(shown(&mut viewer), at(50, 69));
    viewer.view.resize(5);
    assert_eq!(shown(&mut viewer), at(50, 54));
}

#[test]
fn every_row_is_a_slot_of_its_own_also_while_it_is_read() {
    let mut viewer = Viewer::indexed(&lines(100));
    viewer.settle();
    viewer.view.resize(60);
    let slots = viewer.view.window();
    assert_eq!(slots.len(), 60);
    assert!(matches!(slots[0], RowSlot::Read { .. }));
    assert_eq!(slots[59], RowSlot::Waiting);
}

#[test]
fn a_line_directly_below_the_kept_rows_comes_into_view_at_the_bottom() {
    let contents = lines(1_000);
    let mut viewer = Viewer::indexed(&contents);
    viewer.settle();
    let below = (1..=1_000)
        .find(|line| {
            let start = ByteOffset::new(start_of(&contents, *line));
            viewer.view.row(start).is_none()
        })
        .unwrap_or_else(|| panic!("every row is kept"));
    viewer
        .view
        .bring_into_view(ByteOffset::new(start_of(&contents, below)));
    let first = (below - 9) as u32;
    assert_eq!(shown(&mut viewer), at(first, below as u32));
}

#[test]
fn the_end_of_a_source_after_its_last_terminator_is_on_its_last_line() {
    let contents = lines(15);
    let mut viewer = Viewer::indexed(&contents);
    viewer.view.to_end();
    viewer.settle();
    let end = ByteOffset::new(contents.len() as u64);
    viewer.view.bring_into_view(end);
    assert_eq!(viewer.view.next_request(), None, "it is in view already");
    assert_eq!(shown(&mut viewer), at(6, 15));
}
