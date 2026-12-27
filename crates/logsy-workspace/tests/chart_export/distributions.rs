use logsy_analytics::{DistributionLimits, MetricValue, ValueBins, ValueHeatmap, ValueHistogram};
use logsy_workspace::ChartData;

use crate::support::{COUNTS, at, buckets, export, must, sample};

fn bins(count: usize) -> ValueBins {
    must(ValueBins::new(
        0.0,
        1.0,
        count,
        &DistributionLimits::default(),
    ))
}

fn sum(cells: &[&str]) -> u64 {
    cells.iter().map(|cell| must(cell.parse::<u64>())).sum()
}

#[test]
fn a_histogram_has_a_row_per_bin_and_for_the_values_outside() {
    let mut histogram = ValueHistogram::new(bins(3));
    for (line, value) in (1..).zip([-1.0, 0.0, 0.1, 0.5, 0.99, 1.0, 7.0]) {
        histogram.add(&sample(0, MetricValue::Float(value), line));
    }
    let (data, about) = export(ChartData::Histogram {
        metric: "ratio",
        unit: None,
        histogram: &histogram,
        counts: COUNTS,
    });
    assert_eq!(data.header, ["placement", "bin_start", "bin_end", "count"]);
    assert_eq!(
        data.column("placement"),
        ["below", "bin", "bin", "bin", "above"]
    );
    assert_eq!(data.column("count"), ["1", "2", "1", "1", "2"]);
    assert_eq!(sum(&data.column("count")), histogram.total());
    // The edges read back to the engine's exact edges.
    for (row, index) in (1..=3).zip(0..) {
        let (start, end) = must(histogram.bins().range(index).ok_or("bin"));
        assert_eq!(data.column("bin_start")[row].parse(), Ok(start));
        assert_eq!(data.column("bin_end")[row].parse(), Ok(end));
    }
    assert_eq!(data.column("bin_end")[0], "0.0");
    assert_eq!(data.column("bin_start")[0], "");
    assert_eq!(data.column("bin_start")[4], "1.0");
    assert_eq!(data.column("bin_end")[4], "");

    let about = about.pairs();
    for (key, value) in [
        ("kind", "histogram"),
        ("metric", "ratio"),
        ("value_start", "0.0"),
        ("value_end", "1.0"),
        ("bins", "3"),
        ("samples", "7"),
        ("samples_below", "1"),
        ("samples_above", "2"),
        ("events_missing_value", "4"),
    ] {
        assert_eq!(about.get(key).copied(), Some(value), "{key}");
    }
}

#[test]
fn a_heatmap_has_a_row_per_cell_and_accounts_for_every_sample() {
    let limits = DistributionLimits::default();
    let mut heatmap = must(ValueHeatmap::new(buckets(2_000, 1_000), bins(2), &limits));
    for (line, (millis, value)) in (1..).zip([
        (0, 0.2),
        (0, 0.7),
        (1, 0.7),
        (1_500, 0.1),
        (1_500, 5.0),
        (1_600, -1.0),
        (9_000, 0.5),
    ]) {
        heatmap.add(&sample(millis, MetricValue::Float(value), line));
    }
    let (data, about) = export(ChartData::Heatmap {
        metric: "ratio",
        unit: None,
        heatmap: &heatmap,
        counts: COUNTS,
    });
    assert_eq!(
        data.header,
        [
            "bucket_start",
            "bucket_end",
            "placement",
            "bin_start",
            "bin_end",
            "count"
        ]
    );
    assert_eq!(
        data.column("placement"),
        [
            "below", "bin", "bin", "above", "below", "bin", "bin", "above"
        ]
    );
    assert_eq!(
        data.column("count"),
        ["0", "1", "2", "0", "1", "1", "0", "1"]
    );
    assert_eq!(data.column("bucket_start")[3], at(0).to_string());
    assert_eq!(data.column("bucket_start")[4], at(1_000).to_string());
    assert_eq!(
        sum(&data.column("count")) + heatmap.outside_time_range(),
        heatmap.total()
    );
    let about = about.pairs();
    for (key, value) in [
        ("kind", "heatmap"),
        ("buckets", "2"),
        ("bucket_width_seconds", "1"),
        ("range_end", "2026-03-01T09:15:02Z"),
        ("bins", "2"),
        ("samples", "7"),
        ("samples_outside_range", "1"),
    ] {
        assert_eq!(about.get(key).copied(), Some(value), "{key}");
    }
}
