//! "Go to" from a stretch of the Events chart (UI redesign phase 7): only it
//! moves the log, to the first event of the stretch in the file shown, found
//! by a task whose late answer is dropped.

use logsy_app::JumpNotice;

use crate::records::{counted, line_starts, replace};
use crate::support::{Bench, must, some};

/// Where the shown log's selection starts, if a log is shown.
fn at(bench: &mut Bench) -> Option<u64> {
    let view = bench.bench().view()?;
    view.selection().map(|selection| selection.start().get())
}

fn wait_for_search(bench: &mut Bench) {
    bench.wait("the search", |bench| !bench.is_going_to_first_event());
}

#[test]
fn choosing_buckets_moves_nothing_and_go_to_goes_to_the_first_event_of_the_stretch() {
    let (mut bench, _) = counted();
    let before = at(&mut bench);
    let active = some(bench.bench().frequency_mut());
    active.selection_mut().select(1, 240);
    active.selection_mut().extend_to(2, 240);
    bench.frames_for_a_while();
    assert_eq!(at(&mut bench), before);
    // Buckets 10 s to 30 s: the events at 10 s and 25 s.
    bench.bench().go_to_first_event(1..3);
    wait_for_search(&mut bench);
    let wanted = line_starts()[2];
    bench.wait("the line", |bench| {
        bench
            .view()
            .and_then(|view| view.selection())
            .map(|one| one.start().get())
            == Some(wanted)
    });
    assert_eq!(bench.bench().take_jump_notice(), None);
}

#[test]
fn a_stretch_without_an_event_of_the_shown_file_says_so() {
    let (mut bench, _) = counted();
    let before = at(&mut bench);
    bench.bench().go_to_first_event(4..6);
    wait_for_search(&mut bench);
    bench.frame();
    assert_eq!(
        bench.bench().take_jump_notice(),
        Some(JumpNotice::NoEventThere)
    );
    assert_eq!(at(&mut bench), before);
}

#[test]
fn without_a_file_shown_nothing_is_looked_for() {
    let (mut bench, _) = counted();
    must(bench.bench().open_timeline());
    bench.bench().go_to_first_event(0..1);
    assert!(!bench.bench().is_going_to_first_event());
    assert_eq!(
        bench.bench().take_jump_notice(),
        Some(JumpNotice::NoFileShown)
    );
}

#[test]
fn a_late_answer_is_dropped_when_another_tab_is_shown_or_counted_again() {
    let (mut bench, _) = counted();
    let log = bench.bench().session().active();
    bench.bench().go_to_first_event(1..3);
    let timeline = must(bench.bench().open_timeline());
    wait_for_search(&mut bench);
    bench.frames_for_a_while();
    assert_eq!(bench.bench().session().active(), Some(timeline));
    assert_eq!(bench.bench().take_jump_notice(), None);

    bench.bench().session_mut().activate(some(log));
    bench.frames_for_a_while();
    let before = at(&mut bench);
    bench.bench().go_to_first_event(1..3);
    bench.bench().count_now();
    wait_for_search(&mut bench);
    bench.wait_for_end();
    bench.frames_for_a_while();
    assert_eq!(at(&mut bench), before);
    assert_eq!(bench.bench().take_jump_notice(), None);
}

#[test]
fn a_replaced_file_is_not_gone_into() {
    let (mut bench, source) = counted();
    replace(&mut bench, source);
    bench.bench().go_to_first_event(0..1);
    wait_for_search(&mut bench);
    bench.frame();
    assert_eq!(
        bench.bench().take_jump_notice(),
        Some(JumpNotice::ChartStale)
    );
}
