use logsy_model::ByteOffset;

use crate::support::{Viewer, lines, start_of};

#[test]
fn rows_behind_the_index_have_no_number_until_it_gets_there() {
    let contents = lines(1_000);
    let mut viewer = Viewer::new(&contents);
    viewer
        .view
        .to_offset(ByteOffset::new(start_of(&contents, 500)));
    viewer.settle();
    assert_eq!(viewer.shown()[0], "? line 500");
    assert_eq!(viewer.shown()[9], "? line 509");
    viewer.view.scroll_rows(-2);
    viewer.settle();
    assert_eq!(viewer.shown()[0], "? line 498");

    viewer.index_all();
    viewer.settle();
    assert_eq!(viewer.shown()[0], "498 line 498");
    assert_eq!(viewer.shown()[9], "507 line 507");
    viewer.view.scroll_rows(30);
    viewer.settle();
    assert_eq!(viewer.shown()[0], "528 line 528");
}

#[test]
fn rows_counted_from_a_known_line_need_no_index() {
    let mut viewer = Viewer::new(&lines(1_000));
    viewer.settle();
    viewer.view.scroll_rows(300);
    viewer.settle();
    assert_eq!(viewer.shown()[0], "301 line 301");
    viewer.view.scroll_rows(-290);
    viewer.settle();
    assert_eq!(viewer.shown()[0], "11 line 11");
}

#[test]
fn a_number_that_was_known_stays_known() {
    let contents = lines(1_000);
    let mut viewer = Viewer::new(&contents);
    viewer.settle();
    viewer.view.scroll_rows(300);
    viewer.settle();
    // A jump finds its rows from their bytes, without a number.
    viewer
        .view
        .to_offset(ByteOffset::new(start_of(&contents, 305)));
    viewer.settle();
    assert_eq!(viewer.shown()[0], "305 line 305");
}

#[test]
fn the_end_is_shown_before_anything_is_indexed() {
    let mut viewer = Viewer::new(&lines(1_000));
    viewer.view.to_end();
    viewer.settle();
    assert_eq!(viewer.shown()[9], "? line 1000");
    viewer.view.to_start();
    viewer.settle();
    assert_eq!(viewer.shown()[0], "1 line 1", "this one is certain");
}

#[test]
fn getting_the_number_does_not_move_the_window() {
    let contents = lines(1_000);
    let mut viewer = Viewer::new(&contents);
    viewer
        .view
        .to_offset(ByteOffset::new(start_of(&contents, 995)));
    viewer.settle();
    let top = viewer.view.top().offset;
    viewer.index_all();
    viewer.settle();
    assert_eq!(viewer.view.top().offset, top);
    assert_eq!(viewer.view.top().line, Some(991));
}
