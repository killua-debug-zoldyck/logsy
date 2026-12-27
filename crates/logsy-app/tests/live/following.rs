use crate::support::{Live, at};

#[test]
fn a_new_view_follows_and_an_empty_source_has_no_latest_line() {
    let live = Live::new();
    let view = live.source.view();
    assert!(view.is_following());
    assert_eq!(view.latest(), None);
    assert_eq!(view.anchor(), None);
    assert_eq!(view.new_lines(), 0);
}

#[test]
fn the_latest_line_moves_with_every_append() {
    let mut live = Live::with("one\ntwo\n");
    assert_eq!(live.latest(), Some((2, 4, false)));
    live.append("three\n");
    assert_eq!(live.latest(), Some((3, 8, false)));
    assert!(live.source.view().is_following());
    assert_eq!(live.source.view().new_lines(), 0);
}

#[test]
fn a_line_without_its_terminator_is_the_latest_and_marked_partial() {
    let mut live = Live::with("one\ntw");
    assert_eq!(live.latest(), Some((2, 4, true)));
    live.append("o");
    assert_eq!(live.latest(), Some((2, 4, true)));
    live.append("\n");
    assert_eq!(live.latest(), Some((2, 4, false)));
}

#[test]
fn resuming_a_view_that_follows_changes_nothing() {
    let mut live = Live::with("one\n");
    let latest = live.source.view_mut().resume();
    assert_eq!(latest.map(|line| line.position), Some(at(0, 1, 0)));
    assert!(live.source.view().is_following());
}
