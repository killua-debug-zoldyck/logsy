use logsy_app::RowLimits;

use crate::support::{Viewer, lines, must};

#[test]
fn kept_rows_are_bounded_in_number_and_in_memory() {
    let limits = must(RowLimits::new(1_024, 64 * 1024, 500));
    let contents: Vec<u8> = (0..3_000)
        .flat_map(|n| format!("{n} {}\n", "y".repeat(n % 1_500)).into_bytes())
        .collect();
    let mut viewer = Viewer::with_limits(&contents, limits);
    for _ in 0..200 {
        viewer.settle();
        let (rows, bytes) = viewer.view.kept();
        assert!(rows <= 500, "{rows} rows");
        assert!(bytes <= 64 * 1024, "{bytes} bytes");
        assert!(!viewer.shown().contains(&"...".to_owned()));
        viewer.view.scroll_pages(1);
    }
}

#[test]
fn bytes_that_decode_to_far_more_memory_than_text_stay_within_the_bound() {
    // Each valid byte is followed by an invalid one: the map back to the
    // bytes is many times larger than the text.
    let limits = must(RowLimits::new(16 * 1024, 64 * 1024, 500));
    let line: Vec<u8> = b"a\xFF".repeat(20_000);
    let contents: Vec<u8> = (0..100)
        .flat_map(|_| [line.as_slice(), b"\n"].concat())
        .collect();
    let mut viewer = Viewer::with_limits(&contents, limits);
    viewer.settle();
    let (_, bytes) = viewer.view.kept();
    assert!(bytes <= 64 * 1024, "{bytes} bytes");
    assert_eq!(viewer.shown().len(), 10);
    assert!(!viewer.shown().contains(&"...".to_owned()));
}

#[test]
fn scrolling_back_a_little_reads_nothing() {
    let mut viewer = Viewer::indexed(&lines(1_000));
    viewer.settle();
    viewer.view.scroll_rows(8);
    viewer.settle();
    let read = viewer.rows_read;
    viewer.view.scroll_rows(-8);
    viewer.settle();
    assert_eq!(viewer.rows_read, read);
}

#[test]
fn a_view_that_is_released_keeps_its_place_and_reads_it_again() {
    let mut viewer = Viewer::indexed(&lines(1_000));
    viewer.settle();
    viewer.view.scroll_rows(500);
    viewer.settle();
    viewer.view.release();
    assert_eq!(viewer.view.kept(), (0, 0));
    viewer.settle();
    assert_eq!(viewer.shown()[0], "501 line 501");
}

#[test]
fn a_very_tall_window_is_cut_to_what_can_be_kept() {
    let limits = must(RowLimits::new(1_024, 1024 * 1024, 500));
    let mut viewer = Viewer::with_limits(&lines(1_000), limits);
    viewer.view.resize(100_000);
    viewer.settle();
    assert_eq!(viewer.shown().len(), 125);
}
