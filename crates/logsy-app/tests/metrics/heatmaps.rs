//! The heatmap of a series: its values per time bucket and value
//! bin, read in the same pass as the histogram, with exact totals.

use logsy_app::MetricsShape;

use crate::distributions::{log_of, numbers};
use crate::metric_support::{MetricsBench, field, forty_minutes_of};
use crate::support::{must, some};

#[test]
fn every_value_is_in_the_cell_of_its_bucket_and_bin_and_the_totals_add_up() {
    let values = numbers(3_000, -40, 960);
    let mut bench = log_of(&values);
    bench.chart(forty_minutes_of(vec![field("took", "took")]));
    bench.bench().set_metrics_shape(MetricsShape::Heatmap);
    bench.wait_for_metrics();
    let read = bench.read();
    assert_eq!(read.shape(), MetricsShape::Heatmap);
    let series = &read.series()[0];
    let distribution = must(some(series.distribution()).as_ref());
    let heatmap = must(distribution.heatmap().as_ref());
    let histogram = distribution.histogram();
    // The same bins as the histogram, the same buckets as the lines.
    assert_eq!(heatmap.value_bins(), histogram.bins());
    assert_eq!(heatmap.time_buckets().len(), read.bucket_count());
    // Worked out here: value `index` is at `index * 2 % 2400` seconds, in
    // bucket `seconds / 10`.
    let bins = heatmap.value_bins();
    let mut cells = vec![vec![0u64; bins.len()]; read.bucket_count()];
    for (index, value) in values.iter().enumerate() {
        let bucket = index * 2 % 2_400 / 10;
        let bin = (0..bins.len()).find(|bin| {
            let (low, high) = some(bins.range(*bin));
            low <= *value as f64 && (*value as f64) < high
        });
        cells[bucket][some(bin)] += 1;
    }
    for (bucket, row) in cells.iter().enumerate() {
        for (bin, count) in row.iter().enumerate() {
            assert_eq!(heatmap.count(bucket, bin), Some(*count), "{bucket}, {bin}");
        }
        assert_eq!(heatmap.below(bucket), Some(0));
        assert_eq!(heatmap.above(bucket), Some(0));
    }
    // Each bin's column adds up to the histogram's bar; the value out of
    // the range is counted apart, as the series counts it.
    for bin in 0..bins.len() {
        let column: u64 = (0..read.bucket_count())
            .filter_map(|bucket| heatmap.count(bucket, bin))
            .sum();
        assert_eq!(column, histogram.counts()[bin]);
    }
    assert_eq!(heatmap.outside_time_range(), 1);
    assert_eq!(
        heatmap.outside_time_range(),
        series.summary().outside_range()
    );
    assert_eq!(heatmap.total(), 3_001);
}

#[test]
fn a_histogram_read_already_shows_its_heatmap_without_reading_again() {
    let mut bench = log_of(&numbers(50, 0, 10));
    bench.chart(forty_minutes_of(vec![field("took", "took")]));
    bench.bench().set_metrics_shape(MetricsShape::Histogram);
    bench.wait_for_metrics();
    let revision = bench.read().revision();
    bench.bench().set_metrics_shape(MetricsShape::Heatmap);
    bench.frames_for_a_while();
    assert_eq!(bench.read().revision(), revision);
    assert_eq!(bench.read().shape(), MetricsShape::Heatmap);
}
