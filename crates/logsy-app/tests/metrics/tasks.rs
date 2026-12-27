//! Reading the series is a task: it starts by itself once there is a
//! metric, shows progress, can be cancelled, and an old answer never
//! replaces a newer one.

use std::time::{Duration, Instant};

use logsy_app::{MetricsStage, MetricsTab, Progress};

use crate::metric_support::{MetricsBench, field, forty_minutes_of, metric_line, timed_profile};
use crate::support::{Bench, must, some};

fn two_logs() -> Bench {
    let mut bench = Bench::new();
    for name in ["a.log", "b.log"] {
        let text: String = (0..3_000)
            .map(|index| metric_line(index % 60, &format!("took={}ms", index % 7)))
            .collect();
        bench.log(name, &text, timed_profile());
    }
    bench
}

fn total(bench: &Bench) -> u64 {
    ["a.log", "b.log"]
        .iter()
        .map(|name| must(std::fs::metadata(bench.folder.join(name))).len())
        .sum()
}

#[test]
fn progress_reaches_the_total_of_every_pass() {
    let mut bench = two_logs();
    let total = total(&bench);
    let mut choice = forty_minutes_of(vec![field("a", "took"), field("b", "took")]);
    choice.range = None;
    bench.chart(choice);
    // One pass for the times, one for each series.
    let done = Progress {
        completed: 3 * total,
        total: Some(3 * total),
    };
    assert_eq!(bench.read().progress(), done);
    bench.chart(forty_minutes_of(vec![field("a", "took")]));
    assert_eq!(bench.read().progress().total, Some(total));
}

#[test]
fn cancel_keeps_nothing_and_does_not_restart() {
    let mut bench = two_logs();
    must(bench.bench().open_metrics());
    bench
        .bench()
        .set_metrics_choice(forty_minutes_of(vec![field("a", "took")]));
    assert_eq!(bench.metrics().stage(), &MetricsStage::Reading);
    bench.bench().cancel_metrics();
    bench.frames_for_a_while();
    assert_eq!(bench.metrics().stage(), &MetricsStage::Cancelled);
    assert!(bench.metrics().series().is_empty());
}

#[test]
fn a_second_chart_drops_the_late_answer_of_the_first() {
    let mut bench = two_logs();
    must(bench.bench().open_metrics());
    bench
        .bench()
        .set_metrics_choice(forty_minutes_of(vec![field("a", "took")]));
    let b = bench.bench().session().sources()[1].id();
    bench.bench().set_metrics_choice(MetricsTab {
        sources: Some([b].into()),
        ..forty_minutes_of(vec![field("b", "took")])
    });
    // The answer of the first is never shown, not even for a frame.
    let started = Instant::now();
    while started.elapsed() < Duration::from_millis(500)
        || bench.metrics().stage() == &MetricsStage::Reading
    {
        bench.frame();
        if let Some(series) = bench.metrics().series().first() {
            assert_eq!(series.name(), "b");
            assert_eq!(series.summary().total_count(), 3_000);
        }
        assert!(started.elapsed() < Duration::from_secs(60));
        std::thread::sleep(Duration::from_millis(1));
    }
    assert_eq!(bench.read().series()[0].name(), "b");
}

#[test]
fn closing_the_tab_cancels_and_it_comes_back_with_its_metrics() {
    let mut bench = two_logs();
    let tab = bench.chart(forty_minutes_of(vec![field("a", "took")]));
    bench.bench().chart_metrics_now();
    bench.bench().session_mut().close(tab);
    bench.frames_for_a_while();
    assert!(bench.bench().metrics().is_none());
    let back = some(must(bench.bench().session_mut().reopen_closed()));
    bench.wait_for_metrics();
    assert_eq!(bench.metrics().tab(), back);
    let choice = some(bench.bench().metrics_choice(back)).clone();
    assert_eq!(choice.series[0].name, "a");
    assert_eq!(bench.read().series()[0].summary().total_count(), 6_000);
}

#[test]
fn the_drawn_line_is_kept_when_read_again() {
    let mut bench = two_logs();
    bench.chart(forty_minutes_of(vec![field("a", "took")]));
    some(bench.bench().metrics_mut()).set_line(logsy_app::MetricLine::P99);
    bench.bench().chart_metrics_now();
    bench.wait_for_metrics();
    assert_eq!(bench.read().line(), logsy_app::MetricLine::P99);
}
