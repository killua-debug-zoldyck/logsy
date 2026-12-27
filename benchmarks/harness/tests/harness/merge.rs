use logsy_bench::{MergeWorkload, run_merge};

use crate::support::{fact, must, plan};

#[test]
fn every_event_is_merged() {
    let workload = MergeWorkload {
        events: 10_000,
        sources: 3,
        buffer: 100_000,
    };
    let report = must(run_merge(workload, &plan(2)));
    assert_eq!(fact(&report, "merged"), "10000");
    assert_eq!(fact(&report, "out_of_order"), "0");
}

#[test]
fn a_buffer_too_small_for_the_window_is_visible_as_out_of_order_events() {
    let workload = MergeWorkload {
        events: 10_000,
        sources: 3,
        buffer: 2,
    };
    let report = must(run_merge(workload, &plan(1)));
    assert_eq!(fact(&report, "merged"), "10000");
    assert_ne!(fact(&report, "out_of_order"), "0");
}

#[test]
fn empty_workloads_are_refused() {
    for (events, sources) in [(0, 3), (10, 0)] {
        let workload = MergeWorkload {
            events,
            sources,
            ..MergeWorkload::default()
        };
        assert!(run_merge(workload, &plan(1)).is_err());
    }
}
