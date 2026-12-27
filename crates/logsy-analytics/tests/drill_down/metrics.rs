use logsy_analytics::{
    AggregationLimits, BinPlacement, ChartPart, DistributionLimits, FrozenSources,
    MetricAggregator, ValueHeatmap, ValueHistogram,
};

use crate::support::{
    Log, bins, buckets, inputs, lines, must, profile, records, samples, took, varied,
};

#[test]
fn every_time_bucket_leads_to_exactly_its_samples() {
    let (a, b) = (Log::new(&varied(1)), Log::new(&varied(2)));
    let (profile, metric) = (profile(), took());
    let logs = [&a, &b];
    let live = inputs(&logs, &profile);
    let basis = FrozenSources::freeze(&live);
    let frozen = basis.inputs(&live);
    let buckets = buckets(1_003, 1_190, 10);
    let mut chart = MetricAggregator::new(buckets, &AggregationLimits::default());
    let all = samples(&frozen, &metric);
    all.iter().for_each(|sample| chart.add(sample));
    let chart = chart.finish();
    assert!(chart.total_count() > 1_000 && chart.outside_range() > 0);

    for (index, bucket) in chart.buckets().iter().enumerate() {
        let time = must(buckets.time_range(index..index + 1).ok_or("a bucket"));
        let part = ChartPart::Samples {
            metric: &metric,
            time: Some(time),
            values: None,
        };
        let found = records(&basis, &live, &part, bucket.stats().count());
        // They are the very samples, not just as many.
        let expected: Vec<_> = all
            .iter()
            .filter(|sample| time.contains(sample.timestamp.instant()))
            .map(|sample| sample.event)
            .collect();
        assert_eq!(found.records, expected);
    }
}

#[test]
fn several_buckets_lead_to_all_their_samples() {
    let log = Log::new(&varied(3));
    let (profile, metric) = (profile(), took());
    let logs = [&log];
    let live = inputs(&logs, &profile);
    let basis = FrozenSources::freeze(&live);
    let buckets = buckets(1_000, 1_200, 30);
    let mut chart = MetricAggregator::new(buckets, &AggregationLimits::default());
    for sample in samples(&basis.inputs(&live), &metric) {
        chart.add(&sample);
    }
    let chart = chart.finish();
    let count = |range: std::ops::Range<usize>| {
        let counts = chart.buckets()[range].iter().map(|one| one.stats().count());
        counts.sum::<u64>()
    };
    for range in [0..7, 2..5, 6..7] {
        let part = ChartPart::Samples {
            metric: &metric,
            time: buckets.time_range(range.clone()),
            values: None,
        };
        records(&basis, &live, &part, count(range));
    }
}

#[test]
fn every_histogram_bin_leads_to_exactly_its_samples() {
    let log = Log::new(&varied(4));
    let (profile, metric) = (profile(), took());
    let logs = [&log];
    let live = inputs(&logs, &profile);
    let basis = FrozenSources::freeze(&live);
    // Edges on whole tens, where many values are; below and above both occur.
    let bins = bins(10.0, 100.0, 9);
    let mut chart = ValueHistogram::new(bins);
    for sample in samples(&basis.inputs(&live), &metric) {
        chart.add(&sample);
    }
    assert!(chart.below() > 0 && chart.above() > 0);
    let parts = (0..9)
        .map(|index| (BinPlacement::Bin(index), chart.counts()[index]))
        .chain([
            (BinPlacement::Below, chart.below()),
            (BinPlacement::Above, chart.above()),
        ]);
    for (place, expected) in parts {
        let part = ChartPart::Samples {
            metric: &metric,
            time: None,
            values: Some((bins, place)),
        };
        records(&basis, &live, &part, expected);
    }
}

#[test]
fn every_heatmap_cell_leads_to_exactly_its_samples() {
    let log = Log::new(&varied(5));
    let (profile, metric) = (profile(), took());
    let logs = [&log];
    let live = inputs(&logs, &profile);
    let basis = FrozenSources::freeze(&live);
    let (time, values) = (buckets(1_000, 1_160, 40), bins(0.0, 100.0, 5));
    let limits = DistributionLimits::default();
    let mut chart = must(ValueHeatmap::new(time, values, &limits));
    for sample in samples(&basis.inputs(&live), &metric) {
        chart.add(&sample);
    }
    let mut seen = 0;
    for row in 0..time.len() {
        let columns = (0..values.len()).map(|at| (BinPlacement::Bin(at), chart.count(row, at)));
        let all = columns.chain([(BinPlacement::Above, chart.above(row))]);
        for (place, expected) in all {
            let part = ChartPart::Samples {
                metric: &metric,
                time: time.time_range(row..row + 1),
                values: Some((values, place)),
            };
            let expected = must(expected.ok_or("a cell"));
            records(&basis, &live, &part, expected);
            seen += expected;
        }
    }
    assert_eq!(seen + chart.outside_time_range(), chart.total());
}

#[test]
fn a_sample_in_a_stack_trace_leads_to_its_whole_record() {
    let log = Log::new("100 ERROR boom\n  at a took=7\n101 INFO took=8\n");
    let (profile, metric) = (profile(), took());
    let logs = [&log];
    let live = inputs(&logs, &profile);
    let basis = FrozenSources::freeze(&live);
    let part = ChartPart::Samples {
        metric: &metric,
        time: buckets(100, 102, 1).time_range(0..1),
        values: None,
    };
    let found = records(&basis, &live, &part, 1);
    assert_eq!(lines(&found), [(1, 1)]);
    assert_eq!(found.records[0].lines().count(), 2);
}
