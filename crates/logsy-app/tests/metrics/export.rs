//! Exporting the Metrics chart: a folder per series, each with the
//! chosen buckets, their exact statistics and, if given, the picture.

use logsy_app::{ChartExportStage, ChartShot, ExportedChart};

use crate::metric_support::{MetricsBench, field, forty_minutes_of, metric_line, timed_profile};
use crate::support::{Bench, about, csv_rows, some, wait_for_export};

#[test]
fn each_series_is_exported_in_a_folder_of_its_own() {
    let mut bench = Bench::new();
    let text = [
        metric_line(1, "took=10ms ratio=0.5"),
        metric_line(3, "took=30ms"),
        metric_line(12, "took=7ms ratio=1.25"),
    ]
    .concat();
    bench.log("a.log", &text, timed_profile());
    bench.chart(forty_minutes_of(vec![
        field("took", "took"),
        field("ratio", "ratio"),
    ]));
    bench.read();
    let active = some(bench.bench().metrics_mut());
    active.selection_mut().select(0, 240);
    active.selection_mut().extend_to(1, 240);
    let stamp = some(bench.bench().chart_stamp(ExportedChart::Metrics));
    let screen = [7u8; 16];
    let shot = some(ChartShot::cut(
        stamp,
        "took: downsampled".to_owned(),
        (&screen, 2, 2),
        (0, 0, 2, 2),
    ));
    let destination = bench.folder.join("export");
    bench
        .bench()
        .export_chart(ExportedChart::Metrics, destination.clone(), Some(shot));
    assert_eq!(
        wait_for_export(&mut bench),
        ChartExportStage::Exported { rows: 4 }
    );
    for (folder, name, counts) in [
        ("chart_1", "took", ["2", "1"]),
        ("chart_2", "ratio", ["1", "1"]),
    ] {
        let folder = destination.join(folder);
        let about = about(&folder);
        assert_eq!(about["metric"], name);
        assert_eq!(about["title"], name);
        assert_eq!(about["buckets"], "2");
        assert_eq!(about["charted_buckets"], "240");
        assert_eq!(about["picture_drawn"], "took: downsampled");
        assert_eq!(about["complete"], "true");
        assert!(folder.join("chart.png").exists());
        let data = csv_rows(&folder.join("data.csv"));
        let count = some(data[0].iter().position(|column| column == "count"));
        assert_eq!([&data[1][count], &data[2][count]], counts.each_ref());
        // The percentiles that the chart can draw.
        for quantile in [
            "quantile_0.5",
            "quantile_0.9",
            "quantile_0.95",
            "quantile_0.99",
        ] {
            assert!(
                data[0].iter().any(|column| column == quantile),
                "{quantile}"
            );
        }
    }
}
