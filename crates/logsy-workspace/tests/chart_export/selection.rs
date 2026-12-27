//! Exporting the chosen buckets of a chart over time, and a picture of it.

use std::ops::Range;

use logsy_analytics::{
    AggregationLimits, DistributionLimits, MetricAggregator, MetricCounts, MetricValue, TopValues,
    ValueBins, ValueHeatmap, ValueHistogram,
};
use logsy_model::CancellationToken;
use logsy_workspace::{ChartData, ChartExport, ChartPicture, ExportError, export_chart_data};

use crate::support::{COUNTS, Folder, at, buckets, export_with, must, sample};

fn series() -> logsy_analytics::BucketSeries {
    let mut aggregator =
        MetricAggregator::new(buckets(4_000, 1_000), &AggregationLimits::default());
    for (line, millis) in (1..).zip([0, 1_000, 1_500, 2_000, 2_100, 2_200, 3_000, 9_000]) {
        aggregator.add(&sample(millis, MetricValue::Integer(line as i64), line));
    }
    aggregator.finish()
}

fn series_data(series: &logsy_analytics::BucketSeries) -> ChartData<'_> {
    ChartData::MetricSeries {
        metric: "depth",
        unit: None,
        series,
        quantiles: &[],
        counts: COUNTS,
    }
}

#[test]
fn only_the_chosen_buckets_are_rows_and_the_rest_is_counted() {
    let series = series();
    let exported = export_with(series_data(&series), Some(1..3), None);
    assert_eq!(
        exported.data.column("bucket_start"),
        [at(1_000), at(2_000)].map(|t| t.to_string())
    );
    assert_eq!(exported.data.column("count"), ["2", "3"]);
    let about = exported.about.pairs();
    for (key, value) in [
        ("buckets", "2".to_owned()),
        ("range_start", at(1_000).to_string()),
        ("range_end", at(3_000).to_string()),
        ("bucket_width_seconds", "1".to_owned()),
        ("charted_buckets", "4".to_owned()),
        ("charted_range_start", at(0).to_string()),
        ("charted_range_end", at(4_000).to_string()),
        ("samples_in_range", "5".to_owned()),
        ("samples_in_buckets_not_exported", "2".to_owned()),
        ("samples_outside_range", "1".to_owned()),
        ("rows", "2".to_owned()),
    ] {
        assert_eq!(about.get(key).copied(), Some(value.as_str()), "{key}");
    }
    // Every sample is in exactly one of the three counts.
    let sum: u64 = ["samples_in_range", "samples_in_buckets_not_exported"]
        .map(|key| must(about[key].parse::<u64>()))
        .iter()
        .sum();
    assert_eq!(sum, series.total_count());

    // All of them: nothing is left out.
    let exported = export_with(series_data(&series), Some(0..4), None);
    let about = exported.about.pairs();
    assert_eq!(about["samples_in_buckets_not_exported"], "0");
    assert_eq!(about["samples_in_range"], "7");

    // Nothing chosen: the description is that of the whole chart only.
    let exported = export_with(series_data(&series), None, None);
    let about = exported.about.pairs();
    assert_eq!(about["buckets"], "4");
    for key in ["charted_buckets", "samples_in_buckets_not_exported"] {
        assert!(!about.contains_key(key), "{key}");
    }
}

#[test]
fn the_chosen_buckets_of_a_heatmap() {
    let bins = must(ValueBins::new(0.0, 10.0, 2, &DistributionLimits::default()));
    let limits = DistributionLimits::default();
    let mut heatmap = must(ValueHeatmap::new(buckets(3_000, 1_000), bins, &limits));
    for (line, (millis, value)) in (1..).zip([(0, 1.0), (1_000, 6.0), (1_100, 20.0), (2_000, 1.0)])
    {
        heatmap.add(&sample(millis, MetricValue::Float(value), line));
    }
    let exported = export_with(
        ChartData::Heatmap {
            metric: "depth",
            unit: None,
            heatmap: &heatmap,
            counts: COUNTS,
        },
        Some(1..2),
        None,
    );
    // Below, two bins and above, for the one bucket.
    assert_eq!(
        exported.data.column("bucket_start"),
        [at(1_000); 4].map(|t| t.to_string())
    );
    assert_eq!(exported.data.column("count"), ["0", "0", "1", "1"]);
    let about = exported.about.pairs();
    assert_eq!(about["buckets"], "1");
    assert_eq!(about["charted_buckets"], "3");
    // Every sample of the chart, those of the other buckets, and none
    // outside: the rows hold the rest.
    assert_eq!(about["samples"], "4");
    assert_eq!(about["samples_in_buckets_not_exported"], "2");
    assert_eq!(about["samples_outside_range"], "0");
}

#[test]
fn buckets_that_are_not_there_are_refused_before_anything_is_written() {
    let series = series();
    let histogram = ValueHistogram::new(must(ValueBins::new(
        0.0,
        1.0,
        1,
        &DistributionLimits::default(),
    )));
    let top = TopValues::default();
    let cases: [(ChartData<'_>, Range<usize>, Option<usize>); 5] = [
        (series_data(&series), 3..5, Some(4)),
        (series_data(&series), 4..4, Some(4)),
        (series_data(&series), Range { start: 2, end: 1 }, Some(4)),
        (
            ChartData::Histogram {
                metric: "m",
                unit: None,
                histogram: &histogram,
                counts: MetricCounts::default(),
            },
            0..1,
            None,
        ),
        (
            ChartData::TopValues {
                field: "user",
                values: &top,
            },
            0..1,
            None,
        ),
    ];
    for (data, chosen, available) in cases {
        let folder = Folder::new();
        let destination = folder.0.join("export");
        let export = ChartExport {
            title: "t",
            sources: &[],
            data,
            buckets: Some(chosen.clone()),
            picture: None,
        };
        let error = export_chart_data(&destination, &export, &CancellationToken::new())
            .expect_err("no such buckets");
        let ExportError::Buckets {
            chosen: refused,
            available: there,
        } = &error
        else {
            panic!("{error}");
        };
        assert_eq!((refused, *there), (&chosen, available));
        assert!(!destination.exists(), "{error}");
        let text = error.to_string();
        assert!(text.contains("choose"), "{text}");
    }
}

#[test]
fn a_picture_is_written_beside_the_data_and_says_how_it_was_drawn() {
    let series = series();
    let png = b"\x89PNG\r\n\x1a\nnot really";
    let exported = export_with(
        series_data(&series),
        None,
        Some(ChartPicture {
            png,
            drawn: "=downsampled: 8 values drawn as 6 points",
        }),
    );
    assert_eq!(exported.picture.as_deref(), Some(&png[..]));
    let about = exported.about.pairs();
    assert_eq!(about["picture"], "chart.png");
    assert_eq!(
        about["picture_drawn"],
        "'=downsampled: 8 values drawn as 6 points"
    );
    // Without one, neither the file nor the keys.
    let exported = export_with(series_data(&series), None, None);
    assert_eq!(exported.picture, None);
    assert!(!exported.about.pairs().contains_key("picture"));
}
