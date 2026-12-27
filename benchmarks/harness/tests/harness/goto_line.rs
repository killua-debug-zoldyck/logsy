use logsy_bench::{GotoWorkload, run_goto};

use crate::support::{Dataset, fact, must, plan};

#[test]
fn every_lookup_is_timed_and_finds_its_line() {
    let data = Dataset::small();
    let workload = GotoWorkload {
        interval: 64,
        chunk_len: 4096,
        lookups: 50,
    };
    let report = must(run_goto(data.path(), workload, &plan(2)));
    // Lookups of all runs are pooled: each is one measurement.
    let measured = report.measurements("goto_us").expect("metric");
    assert_eq!(measured.count(), 100);
    assert_eq!(fact(&report, "lines_found"), "100");
    assert_eq!(
        fact(&report, "lines"),
        data.summary.physical_lines.to_string()
    );
}

#[test]
fn the_lookups_cover_the_file() {
    let data = Dataset::small();
    let workload = GotoWorkload {
        interval: 64,
        chunk_len: 4096,
        lookups: 100,
    };
    let report = must(run_goto(data.path(), workload, &plan(1)));
    let lines = data.summary.physical_lines;
    let lowest = must(fact(&report, "lowest_line").parse::<u64>());
    let highest = must(fact(&report, "highest_line").parse::<u64>());
    assert!(lowest >= 1 && lowest <= lines / 10, "lowest {lowest}");
    assert!(
        highest <= lines && highest >= lines - lines / 10,
        "highest {highest} of {lines}"
    );
}

#[test]
fn no_lookups_are_refused() {
    let data = Dataset::small();
    let workload = GotoWorkload {
        lookups: 0,
        ..GotoWorkload::default()
    };
    assert!(run_goto(data.path(), workload, &plan(1)).is_err());
}
