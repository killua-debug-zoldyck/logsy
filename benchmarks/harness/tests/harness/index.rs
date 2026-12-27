use std::fs;

use logsy_bench::{CacheState, IndexWorkload, RunPlan, run_index};

use crate::support::{Dataset, fact, must, plan};

#[test]
fn the_whole_file_is_indexed_in_every_run() {
    let data = Dataset::small();
    let workload = IndexWorkload {
        interval: 256,
        chunk_len: 4096,
    };
    let report = must(run_index(data.path(), workload, &plan(3)));
    assert_eq!(fact(&report, "bytes"), data.summary.bytes.to_string());
    assert_eq!(
        fact(&report, "lines"),
        data.summary.physical_lines.to_string()
    );
    for metric in ["open_ms", "index_ms", "index_mib_per_s"] {
        let measured = report.measurements(metric).expect("metric");
        assert_eq!(measured.count(), 3, "{metric}");
        assert!(measured.min() > 0.0, "{metric}");
    }
}

#[test]
fn a_smaller_interval_keeps_more_checkpoints() {
    let data = Dataset::small();
    let heap = |interval| {
        let workload = IndexWorkload {
            interval,
            chunk_len: 4096,
        };
        let report = must(run_index(data.path(), workload, &plan(1)));
        must(fact(&report, "index_heap_bytes").parse::<u64>())
    };
    assert!(heap(16) > heap(256));
}

#[test]
fn a_cold_run_indexes_the_same_lines_and_leaves_the_file_unchanged() {
    let data = Dataset::small();
    let before = must(fs::read(data.path()));
    let cold = must(RunPlan::new(2, CacheState::Cold));
    let report = must(run_index(data.path(), IndexWorkload::default(), &cold));
    assert_eq!(
        fact(&report, "lines"),
        data.summary.physical_lines.to_string()
    );
    assert_eq!(fact(&report, "cache"), "cold");
    assert_eq!(must(fs::read(data.path())), before);
}

#[test]
fn invalid_parameters_are_refused() {
    let data = Dataset::small();
    for workload in [
        IndexWorkload {
            interval: 0,
            chunk_len: 4096,
        },
        IndexWorkload {
            interval: 256,
            chunk_len: 0,
        },
    ] {
        assert!(run_index(data.path(), workload, &plan(1)).is_err());
    }
}

#[test]
fn a_missing_file_is_an_error_naming_it() {
    let error = run_index(
        std::path::Path::new("no-such-file.log"),
        IndexWorkload::default(),
        &plan(1),
    )
    .expect_err("missing file");
    assert!(error.to_string().contains("no-such-file.log"), "{error}");
}
