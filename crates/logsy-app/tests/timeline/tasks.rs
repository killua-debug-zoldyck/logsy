//! Building is a task: progress, cancellation and late answers.

use logsy_app::{Progress, TimelineFilterChange, TimelineStage};

use crate::support::{Bench, must, some, text_in_utc, text_line};

fn two_logs() -> Bench {
    let mut bench = Bench::new();
    for name in ["a.log", "b.log"] {
        let text: String = (0..3000)
            .map(|at| text_line(at % 60, "INFO", "x"))
            .collect();
        bench.log(name, &text, text_in_utc());
    }
    bench
}

#[test]
fn progress_reaches_the_total_of_the_sources() {
    let mut bench = two_logs();
    let total = ["a.log", "b.log"]
        .iter()
        .map(|name| must(std::fs::metadata(bench.folder.join(name))).len())
        .sum::<u64>();
    bench.build();
    let done = Progress {
        completed: total,
        total: Some(total),
    };
    assert_eq!(bench.active().progress(), done);
}

#[test]
fn cancelling_keeps_nothing_and_does_not_start_again() {
    let mut bench = two_logs();
    must(bench.bench().open_timeline());
    bench.bench().build_timeline_now();
    assert_eq!(bench.active().stage(), &TimelineStage::Building);
    bench.bench().cancel_timeline();
    bench.frames_for_a_while();
    assert_eq!(bench.active().stage(), &TimelineStage::Cancelled);
    assert!(bench.active().timeline().is_none());
}

#[test]
fn a_second_build_drops_the_late_answer_of_the_first() {
    let mut bench = two_logs();
    must(bench.bench().open_timeline());
    bench.bench().build_timeline_now();
    let b = bench.bench().session().sources()[1].id();
    bench.bench().set_timeline_filter(TimelineFilterChange {
        sources: Some([b].into()),
        ..TimelineFilterChange::default()
    });
    bench.wait_for_end();
    bench.frames_for_a_while();
    assert_eq!(bench.timeline().counts().hidden.source, 3000);
}

#[test]
fn closing_the_tab_drops_the_build_and_the_timeline() {
    let mut bench = two_logs();
    let tab = bench.build();
    bench.bench().build_timeline_now();
    bench.bench().session_mut().close(tab);
    bench.frames_for_a_while();
    assert!(bench.bench().timeline().is_none());
    // Brought back, it is built again.
    let tab = some(must(bench.bench().session_mut().reopen_closed()));
    bench.wait_for_end();
    assert_eq!(bench.active().tab(), tab);
    assert_eq!(bench.timeline().len(), 6000);
}

#[test]
fn a_build_goes_on_while_another_tab_is_shown() {
    let mut bench = two_logs();
    must(bench.bench().open_timeline());
    bench.bench().build_timeline_now();
    let first = bench.bench().session().tabs()[0].id();
    bench.bench().session_mut().activate(first);
    bench.wait_for_end();
    assert_eq!(bench.timeline().len(), 6000);
}
