use std::fs;
use std::path::Path;

use logsy_analytics::{AggregationLimits, MetricAggregator, MetricCounts};
use logsy_model::{CancellationToken, SourceId};
use logsy_workspace::{
    ChartData, ChartExport, ChartSource, ExportError, ExportOutcome, SourceCoverage,
    export_chart_data,
};

use crate::csv_reader::Table;
use crate::support::{Folder, buckets, must};

fn export_to(
    destination: &Path,
    sources: &[ChartSource<'_>],
    cancel: &CancellationToken,
) -> Result<ExportOutcome, ExportError> {
    let series =
        MetricAggregator::new(buckets(2_000, 1_000), &AggregationLimits::default()).finish();
    export_chart_data(
        destination,
        &ChartExport {
            title: "+title",
            sources,
            data: ChartData::MetricSeries {
                metric: "m",
                unit: None,
                series: &series,
                quantiles: &[],
                counts: MetricCounts::default(),
            },
            buckets: None,
            picture: None,
        },
        cancel,
    )
}

#[test]
fn an_existing_destination_is_refused_and_untouched() {
    let folder = Folder::new();
    let empty = folder.0.join("empty");
    let file = folder.0.join("file.csv");
    must(fs::create_dir(&empty));
    must(fs::write(&file, "mine"));
    for destination in [&empty, &file] {
        assert!(matches!(
            export_to(destination, &[], &CancellationToken::new()),
            Err(ExportError::DestinationExists { .. })
        ));
    }
    assert_eq!(must(fs::read_dir(&empty)).count(), 0);
    assert_eq!(must(fs::read_to_string(&file)), "mine");
}

#[test]
fn a_cancelled_export_is_marked_incomplete_and_kept() {
    let folder = Folder::new();
    let destination = folder.0.join("export");
    let cancel = CancellationToken::new();
    cancel.cancel();
    assert!(matches!(
        export_to(&destination, &[], &cancel),
        Ok(ExportOutcome::Cancelled { records: 0 })
    ));
    let about = must(fs::read_to_string(destination.join("about.csv")));
    let about = Table::parse(&about);
    assert!(!about.pairs().contains_key("complete"));
    assert!(destination.join("data.csv").exists());
}

#[test]
fn sources_that_were_not_read_completely_are_disclosed() {
    let folder = Folder::new();
    let destination = folder.0.join("export");
    let source = |id, path, coverage| ChartSource {
        id: SourceId::from_raw(id),
        path: Path::new(path),
        coverage,
    };
    let sources = [
        source(1, "=a.log", SourceCoverage::Complete),
        source(2, "b.log", SourceCoverage::Partial),
        source(3, "c.log", SourceCoverage::Failed),
    ];
    must(export_to(&destination, &sources, &CancellationToken::new()));
    let about = must(fs::read_to_string(destination.join("about.csv")));
    let about = Table::parse(&about);
    let about = about.pairs();
    assert_eq!(about["title"], "'+title");
    assert_eq!(about["source_1_path"], "'=a.log");
    assert_eq!(
        ["source_1_read", "source_2_read", "source_3_read"].map(|key| about[key]),
        ["complete", "partial", "failed"]
    );
}
