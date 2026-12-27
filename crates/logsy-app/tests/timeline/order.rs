//! The order of the events: by time, then by source, then by file.

use std::time::Duration;

use logsy_app::WorkbenchConfig;
use logsy_parser::{MergeConfig, Placement, ReorderWindow, TimelineConfig};

use crate::support::{Bench, json, json_line, must, row, text_in_utc, text_line};

#[test]
fn events_of_two_formats_are_listed_by_time() {
    let mut bench = Bench::new();
    let text = [(0, "a"), (20, "c")].map(|(at, m)| text_line(at, "INFO", m));
    bench.log("app.log", &text.concat(), text_in_utc());
    let lines = [(10, "b"), (30, "d")].map(|(at, m)| json_line(at, "info", m));
    bench.log("api.jsonl", &lines.concat(), json());
    bench.build();
    assert_eq!(
        bench.rows(),
        [
            row("app.log", 1),
            row("api.jsonl", 1),
            row("app.log", 2),
            row("api.jsonl", 2)
        ]
    );
    assert_eq!(bench.timeline().counts().shown, 4);
}

#[test]
fn equal_times_keep_source_then_file_order() {
    let mut bench = Bench::new();
    let text: String = (0..20).map(|_| text_line(5, "INFO", "same")).collect();
    let lines: String = (0..20).map(|_| json_line(5, "info", "same")).collect();
    bench.log("one.log", &text, text_in_utc());
    bench.log("two.jsonl", &lines, json());
    bench.build();
    let expected: Vec<_> = ["one.log", "two.jsonl"]
        .iter()
        .flat_map(|label| (1..=20).map(|line| row(label, line)))
        .collect();
    assert_eq!(bench.rows(), expected);
}

#[test]
fn a_late_event_stands_at_its_time_and_is_marked() {
    let mut bench = Bench::new();
    let text = [0, 60, 10, 70].map(|at| text_line(at, "INFO", "x"));
    bench.log("app.log", &text.concat(), text_in_utc());
    bench.build();
    let lines: Vec<_> = bench.rows().into_iter().map(|(_, line)| line).collect();
    assert_eq!(lines, [1, 3, 2, 4]);
    use Placement::{InOrder, OutOfOrder};
    assert_eq!(bench.placements(), [InOrder, OutOfOrder, InOrder, InOrder]);
    assert_eq!(bench.timeline().counts().out_of_order, 1);
}

#[test]
fn the_configured_reorder_window_decides_which_events_are_late() {
    let text = [0, 3, 1].map(|at| text_line(at, "INFO", "x")).concat();
    // Two seconds late: within the default five, beyond a one-second window.
    for (window_ms, late) in [(5_000, 0), (1_000, 1)] {
        let window = must(ReorderWindow::new(Duration::from_millis(window_ms)));
        let merge = MergeConfig::new(window, MergeConfig::default().max_buffered_events());
        let mut bench = Bench::with(WorkbenchConfig {
            timeline: TimelineConfig {
                merge: must(merge),
                ..TimelineConfig::default()
            },
            ..WorkbenchConfig::default()
        });
        bench.log("app.log", &text, text_in_utc());
        bench.build();
        assert_eq!(bench.timeline().counts().out_of_order, late, "{window_ms}");
    }
}

#[test]
fn a_stack_trace_is_one_entry() {
    let mut bench = Bench::new();
    let text = format!(
        "{}  at a.B\n  at a.C\n{}",
        text_line(0, "ERROR", "broke"),
        text_line(1, "INFO", "on")
    );
    bench.log("app.log", &text, text_in_utc());
    bench.build();
    assert_eq!(bench.rows(), [row("app.log", 1), row("app.log", 4)]);
    let timeline = bench.timeline();
    let lines = timeline.entry(0).map(|entry| entry.event().lines());
    assert_eq!(lines.map(|lines| lines.last()), Some(3));
}

#[test]
fn untimed_lines_follow_their_predecessor_and_are_counted() {
    let mut bench = Bench::new();
    let text = format!(
        "{}{{\"level\":\"info\"}}\n{}",
        json_line(0, "info", "a"),
        json_line(20, "info", "c")
    );
    bench.log("a.jsonl", &text, json());
    bench.log("b.jsonl", &json_line(10, "info", "b"), json());
    bench.build();
    let expected = [
        row("a.jsonl", 1),
        row("a.jsonl", 2),
        row("b.jsonl", 1),
        row("a.jsonl", 3),
    ];
    assert_eq!(bench.rows(), expected);
    assert_eq!(bench.timeline().counts().untimed.missing, 1);
    assert_eq!(bench.placements()[1], Placement::Untimed);
}
