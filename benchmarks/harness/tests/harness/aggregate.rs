use logsy_bench::{AggregateWorkload, run_aggregate};

use crate::support::{fact, must, plan};

#[test]
fn every_sample_is_aggregated() {
    let workload = AggregateWorkload {
        samples: 20_000,
        buckets: 4,
        bins: 1024,
        accuracy: 0.01,
    };
    let report = must(run_aggregate(workload, &plan(2)));
    assert_eq!(fact(&report, "aggregated"), "20000");
    assert_eq!(fact(&report, "collapsed_buckets"), "0");
    assert_eq!(
        report
            .measurements("aggregate_ns_per_sample")
            .expect("metric")
            .count(),
        2
    );
}

#[test]
fn too_few_bins_are_reported_as_collapsed() {
    let workload = AggregateWorkload {
        samples: 20_000,
        buckets: 4,
        bins: 64,
        accuracy: 0.01,
    };
    let report = must(run_aggregate(workload, &plan(1)));
    assert_eq!(fact(&report, "collapsed_buckets"), "4");
}

#[test]
fn empty_workloads_are_refused() {
    for (samples, buckets) in [(0, 4), (100, 0), (3, 4)] {
        let workload = AggregateWorkload {
            samples,
            buckets,
            ..AggregateWorkload::default()
        };
        assert!(run_aggregate(workload, &plan(1)).is_err());
    }
}
