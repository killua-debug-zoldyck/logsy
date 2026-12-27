//! Several charts in one export: a folder each, in one new folder.

use std::fs;

use logsy_analytics::{AggregationLimits, MetricAggregator, MetricCounts, MetricValue};
use logsy_model::CancellationToken;
use logsy_workspace::{ChartData, ChartExport, ExportError, ExportOutcome, export_charts};

use crate::csv_reader::Table;
use crate::support::{Folder, buckets, must, sample};

fn exports(series: &logsy_analytics::BucketSeries) -> [ChartExport<'_>; 2] {
    let export = |title| ChartExport {
        title,
        sources: &[],
        data: ChartData::MetricSeries {
            metric: title,
            unit: None,
            series,
            quantiles: &[],
            counts: MetricCounts::default(),
        },
        buckets: Some(1..2),
        picture: None,
    };
    [export("depth"), export("latency")]
}

fn series() -> logsy_analytics::BucketSeries {
    let mut aggregator =
        MetricAggregator::new(buckets(2_000, 1_000), &AggregationLimits::default());
    aggregator.add(&sample(1_500, MetricValue::Integer(3), 1));
    aggregator.finish()
}

#[test]
fn each_chart_is_a_complete_export_of_its_own() {
    let folder = Folder::new();
    let destination = folder.0.join("export");
    let series = series();
    let outcome = must(export_charts(
        &destination,
        &exports(&series),
        &CancellationToken::new(),
    ));
    let ExportOutcome::Completed(summary) = outcome else {
        panic!("nothing cancelled it");
    };
    assert_eq!(summary.records, 2, "a row each");
    let mut bytes = 0;
    for (name, title) in [("chart_1", "depth"), ("chart_2", "latency")] {
        let part = destination.join(name);
        let about = Table::parse(&must(fs::read_to_string(part.join("about.csv"))));
        let about = about.pairs();
        assert_eq!(about["title"], title);
        assert_eq!(about["complete"], "true");
        bytes += must(fs::metadata(part.join("data.csv"))).len();
    }
    assert_eq!(summary.bytes, bytes);
    assert_eq!(must(fs::read_dir(&destination)).count(), 2);

    // Never into what exists.
    assert!(matches!(
        export_charts(&destination, &exports(&series), &CancellationToken::new()),
        Err(ExportError::DestinationExists { .. })
    ));
}

#[test]
fn a_cancelled_export_stops_and_a_bad_choice_writes_nothing() {
    let folder = Folder::new();
    let series = series();
    let destination = folder.0.join("cancelled");
    let cancel = CancellationToken::new();
    cancel.cancel();
    assert_eq!(
        must(export_charts(&destination, &exports(&series), &cancel)),
        ExportOutcome::Cancelled { records: 0 }
    );
    assert!(destination.join("chart_1").exists());
    assert!(!destination.join("chart_2").exists(), "it stopped");

    // The second chart's buckets are refused before the first is written.
    let destination = folder.0.join("refused");
    let mut bad = exports(&series);
    bad[1].buckets = Some(5..6);
    assert!(matches!(
        export_charts(&destination, &bad, &CancellationToken::new()),
        Err(ExportError::Buckets { .. })
    ));
    assert!(!destination.exists());
}
