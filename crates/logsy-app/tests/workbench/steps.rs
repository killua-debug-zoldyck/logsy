//! Going from match to match.

use logsy_app::Step::{Next, Previous};
use logsy_app::{SearchStage, StepNotice};
use logsy_model::ByteOffset;

use crate::support::{Bench, active, lines, regex, slowly, some, word};

/// 1,000 lines with a match in each hundredth.
fn bench() -> Bench {
    Bench::showing(text())
}

fn text() -> String {
    lines(1_000, |line| line % 100 == 0)
}

/// Where a line of [`text`] starts.
fn start_of(line: usize) -> ByteOffset {
    ByteOffset::new(lines(line - 1, |line| line % 100 == 0).len() as u64)
}

/// Scrolls so that `line` is the first in view.
fn scroll_to(bench: &mut Bench, line: usize) {
    let mut view = some(bench.bench().view());
    view.rows.to_offset(start_of(line));
    view.moved(false);
    bench.settle();
}

#[test]
fn a_search_goes_to_the_first_match_and_steps_go_on_from_there() {
    let mut bench = bench();
    bench.search("hit");
    assert_eq!(bench.current_line(), Some(100));
    assert_eq!(bench.active().current_index(), Some(0));
    assert_eq!(bench.active().notice(), None);
    assert_eq!(bench.step(Next), Some(200));
    assert_eq!(bench.step(Next), Some(300));
    assert_eq!(bench.active().current_index(), Some(2));
    assert_eq!(bench.step(Previous), Some(200));
    let found = some(bench.active().current());
    let place = (found.matched.start().get(), found.matched.end().get());
    assert_eq!(bench.selected(), Some(place));
    let top = some(bench.top_line());
    assert!((181..=200).contains(&top), "200 is not in view from {top}");
}

#[test]
fn both_ends_go_on_at_the_other_and_say_so() {
    let mut bench = bench();
    bench.search("hit");
    assert_eq!(bench.step(Previous), Some(1_000));
    assert_eq!(bench.active().notice(), Some(StepNotice::WentOnFromEnd));
    assert_eq!(bench.step(Previous), Some(900));
    assert_eq!(bench.active().notice(), None);
    assert_eq!(bench.step(Next), Some(1_000));
    assert_eq!(bench.step(Next), Some(100));
    assert_eq!(bench.active().notice(), Some(StepNotice::WentOnFromStart));
}

#[test]
fn the_search_starts_at_the_rows_in_view() {
    let mut bench = bench();
    scroll_to(&mut bench, 450);
    bench.search("hit");
    assert_eq!(bench.current_line(), Some(500));
    assert_eq!(bench.active().notice(), None);
    bench.search("nowhere");
    assert_eq!(bench.active().notice(), Some(StepNotice::NoMatch));
    // It is only before this place, so the search goes on at the start.
    bench.search("line 123");
    assert_eq!(bench.current_line(), Some(123));
    assert_eq!(bench.active().notice(), Some(StepNotice::WentOnFromStart));
}

#[test]
fn a_view_that_follows_searches_from_the_start_and_pauses() {
    let mut bench = Bench::with(Default::default());
    bench.open("app.log", text());
    assert!(some(bench.bench().view()).follow.is_following());
    bench.search("hit");
    assert_eq!(bench.current_line(), Some(100));
    assert!(!some(bench.bench().view()).follow.is_following());
    assert!(some(bench.top_line()) <= 100);
}

#[test]
fn steps_start_where_the_user_clicked_since() {
    let mut bench = bench();
    bench.search("hit");
    some(bench.bench().view()).select(start_of(450), start_of(450));
    assert_eq!(bench.step(Next), Some(500));
    some(bench.bench().view()).select(start_of(450), start_of(450));
    assert_eq!(bench.step(Previous), Some(400));
    // A place right before a match: that one is the next.
    let found = some(bench.active().current()).matched;
    some(bench.bench().view()).select(found.start(), found.start());
    assert_eq!(bench.step(Next), Some(400));
    // Another match selected by hand, backwards: the one behind it.
    let end_of_500 = start_of(501).get() - 1;
    let by_hand = [end_of_500, end_of_500 - 3].map(ByteOffset::new);
    some(bench.bench().view()).select(by_hand[0], by_hand[1]);
    assert_eq!(bench.step(Next), Some(600));
}

#[test]
fn a_step_without_a_place_starts_at_the_first_row() {
    let mut bench = bench();
    bench.search("hit");
    bench.step(Next);
    some(bench.bench().view()).clear_selection();
    scroll_to(&mut bench, 100);
    assert_eq!(bench.step(Next), Some(100), "the first row counts");
    some(bench.bench().view()).clear_selection();
    scroll_to(&mut bench, 101);
    assert_eq!(bench.step(Next), Some(200));
}

#[test]
fn a_step_in_a_view_that_follows_starts_at_the_first_line() {
    let mut bench = bench();
    bench.search("hit");
    bench.step(Next);
    let mut view = some(bench.bench().view());
    view.clear_selection();
    view.resume();
    bench.settle();
    assert_eq!(bench.step(Next), Some(100));
    assert_eq!(bench.active().notice(), None);
}

#[test]
fn a_result_is_picked_by_its_index() {
    let mut bench = bench();
    bench.search("hit");
    bench.bench().go_to_result(6);
    bench.settle();
    assert_eq!(bench.current_line(), Some(700));
    let top = some(bench.top_line());
    assert!((681..=700).contains(&top), "700 is not in view from {top}");
    assert_eq!(bench.step(Next), Some(800));
    bench.bench().go_to_result(10);
    assert_eq!(bench.current_line(), Some(800), "there is no such result");
}

#[test]
fn empty_matches_are_passed_one_by_one() {
    let mut bench = Bench::showing("a\nb\nc\n");
    bench.start(regex("^"));
    bench.wait_for_end();
    assert_eq!(bench.current_line(), Some(1));
    assert_eq!(bench.step(Next), Some(2));
    assert_eq!(bench.step(Next), Some(3));
    assert_eq!(bench.step(Next), Some(1));
    assert_eq!(bench.step(Previous), Some(3));
    assert_eq!(bench.step(Previous), Some(2));
}

#[test]
fn an_empty_match_pauses_too() {
    let mut bench = Bench::with(Default::default());
    bench.open("app.log", text());
    bench.start(regex("^"));
    bench.wait_for_end();
    assert_eq!(bench.current_line(), Some(1));
    assert!(!some(bench.bench().view()).follow.is_following());
}

#[test]
fn several_matches_in_a_line_are_passed_one_by_one() {
    let mut bench = Bench::showing("hit hit\nhithit\n");
    bench.search("hit");
    let mut places = vec![bench.selected()];
    for _ in 0..4 {
        bench.step(Next);
        places.push(bench.selected());
    }
    let expected = [(0, 3), (4, 7), (8, 11), (11, 14), (0, 3)].map(Some);
    assert_eq!(places, expected);
}

#[test]
fn a_running_search_says_that_there_may_be_more() {
    let rest = lines(400_000, |line| line == 400_000);
    let text = format!("a hit\nanother hit\n{rest}");
    let mut bench = Bench::showing_with(slowly(), text);
    bench.start(word("hit"));
    bench.wait("two matches", |bench| active(bench).totals().found == 2);
    bench.frame();
    bench.settle();
    assert_eq!(bench.step(Previous), Some(1));
    assert_eq!(bench.active().notice(), Some(StepNotice::NoneEarlier));
    assert_eq!(bench.step(Next), Some(2));
    assert_eq!(bench.step(Next), Some(2), "it stays");
    assert_eq!(bench.active().notice(), Some(StepNotice::NoneFurtherYet));
    assert_eq!(bench.active().stage(), &SearchStage::Running);
    bench.bench().stop_search();
    bench.wait_for_end();
    bench.step(Next);
    assert_eq!(bench.active().notice(), Some(StepNotice::NoneFurtherKnown));
    assert_eq!(bench.current_line(), Some(2));
}

#[test]
fn a_user_who_moves_on_is_not_pulled_back() {
    let text = lines(50_000, |line| line == 50_000);
    let mut bench = Bench::showing_with(slowly(), text);
    bench.start(word("hit"));
    for _ in 0..3 {
        bench.frame();
    }
    let mut view = some(bench.bench().view());
    view.rows.scroll_rows(5);
    view.moved(true);
    bench.wait_for_end();
    assert_eq!(bench.totals().found, 1);
    assert_eq!(bench.top_line(), Some(6));
    assert_eq!(bench.active().current(), None);
    assert_eq!(bench.step(Next), Some(50_000), "only when asked");
}
