//! Counting is a task: it counts by itself once, shows progress, can be
//! cancelled, and an old answer never replaces a newer one.

use logsy_app::{FrequencyChoice, FrequencyStage, Progress};

use crate::support::{Bench, forty_minutes_for, must, some, text_in_utc, text_line};

fn two_logs() -> Bench {
    let mut bench = Bench::new();
    for name in ["a.log", "b.log"] {
        let text: String = (0..3_000)
            .map(|at| text_line(at % 60, "INFO", "x"))
            .collect();
        bench.log(name, &text, text_in_utc());
    }
    bench
}

#[test]
fn it_counts_by_itself_once_shown_and_progress_reaches_the_total() {
    let mut bench = two_logs();
    let total = ["a.log", "b.log"]
        .iter()
        .map(|name| must(std::fs::metadata(bench.folder.join(name))).len())
        .sum::<u64>();
    bench.count();
    let counted = bench.counted();
    // Two passes when no range is given: the first finds the times.
    let done = Progress {
        completed: 2 * total,
        total: Some(2 * total),
    };
    assert_eq!(counted.progress(), done);
    assert_eq!(
        some(counted.values(0..counted.window().total())).total,
        6_000
    );
}

#[test]
fn cancel_keeps_nothing_and_does_not_restart() {
    let mut bench = two_logs();
    bench.bench().show_frequency();
    bench.bench().count_now();
    assert_eq!(bench.active().stage(), &FrequencyStage::Counting);
    bench.bench().cancel_count();
    bench.frames_for_a_while();
    assert_eq!(bench.active().stage(), &FrequencyStage::Cancelled);
    assert!(bench.active().frequency().is_none());
}

#[test]
fn a_second_count_drops_the_late_answer_of_the_first() {
    let mut bench = two_logs();
    bench.bench().show_frequency();
    bench.bench().count_now();
    let b = bench.bench().session().sources()[1].id();
    bench.bench().set_frequency_choice(FrequencyChoice {
        sources: Some([b].into()),
        ..forty_minutes_for(None)
    });
    // The answer of the first is never shown, not even for a frame.
    let started = std::time::Instant::now();
    while started.elapsed() < std::time::Duration::from_millis(500)
        || bench.active().stage() == &FrequencyStage::Counting
    {
        bench.frame();
        if let Some(values) = bench.active().values(0..240) {
            assert_eq!(values.total, 3_000);
        }
        assert!(started.elapsed() < std::time::Duration::from_secs(60));
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    assert_eq!(some(bench.counted().values(0..240)).total, 3_000);
}

#[test]
fn a_count_goes_on_while_the_chart_is_hidden_and_keeps_its_choice() {
    let mut bench = two_logs();
    let b = bench.bench().session().sources()[1].id();
    bench.bench().show_frequency();
    bench.bench().set_frequency_choice(FrequencyChoice {
        sources: Some([b].into()),
        ..forty_minutes_for(None)
    });
    bench.bench().hide_frequency();
    bench.wait_for_end();
    bench.bench().show_frequency();
    let choice = bench.bench().frequency_choice().clone();
    assert_eq!(choice.sources, Some([b].into()));
    assert_eq!(some(bench.counted().values(0..240)).total, 3_000);
}

#[test]
fn a_count_goes_on_while_another_tab_is_shown() {
    let mut bench = two_logs();
    bench.bench().show_frequency();
    bench.bench().count_now();
    let first = bench.bench().session().tabs()[0].id();
    bench.bench().session_mut().activate(first);
    bench.wait_for_end();
    assert_eq!(bench.counted().stage(), &FrequencyStage::Counted);
}
