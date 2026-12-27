use std::fs;

use logsy_analytics::{TimedSource, count_events};
use logsy_io::{EncodingChoice, PositionedReader, ReadLimits, detect_source_encoding};
use logsy_model::{CancellationToken, FileGeneration, SourceId};
use logsy_parser::{FieldSource, Query, SearchConfig};
use logsy_search::{LiteralPattern, Matcher};
use logsy_workspace::{ChartData, ExportError, export_chart_data};

use crate::support::{Folder, at, buckets, export, export_with, must, profile};

const LOG: &str = "2026-03-01 09:15:00 INFO  started\n\
                   2026-03-01 09:15:00 ERROR timeout\n\
                   2026-03-01 09:15:01 LOUD  timeout\n\
                   no timestamp here\n\
                   2026-13-01 09:15:01 INFO  month 13\n\
                   2026-03-01 10:00:00 INFO  later\n";

fn query(text: &str) -> Query {
    Query::from(must(Matcher::literal(&LiteralPattern {
        text: text.to_owned(),
        ..LiteralPattern::default()
    })))
}

#[test]
fn counts_by_severity_and_query_and_the_events_left_out() {
    let folder = Folder::new();
    let path = folder.0.join("app.log");
    must(fs::write(&path, LOG));
    let reader = must(PositionedReader::open(&path, ReadLimits::default()));
    let profile = profile();
    let input = TimedSource {
        source: FieldSource {
            reader: &reader,
            encoding: must(detect_source_encoding(&reader, EncodingChoice::Detect)),
            source: SourceId::from_raw(4),
            generation: FileGeneration::FIRST,
            profile: &profile,
        },
        zone: None,
        reference_year: None,
    };
    let (frequency, _) = count_events(
        &[input],
        buckets(3_000, 1_000),
        &[query("timeout"), query("started")],
        &SearchConfig::default(),
        &CancellationToken::new(),
        |_| {},
    );

    let (data, about) = export(ChartData::EventFrequency {
        frequency: &frequency,
        query_names: &["Time, outs", "=started"],
    });
    assert_eq!(
        data.header,
        [
            "bucket_start",
            "bucket_end",
            "total",
            "trace",
            "debug",
            "info",
            "warning",
            "error",
            "critical",
            "unknown_severity",
            "query_1",
            "query_2"
        ]
    );
    assert_eq!(data.column("bucket_start")[1], at(1_000).to_string());
    for (column, counts) in [
        ("total", ["2", "1", "0"]),
        ("info", ["1", "0", "0"]),
        ("error", ["1", "0", "0"]),
        ("unknown_severity", ["0", "1", "0"]),
        ("query_1", ["1", "1", "0"]),
        ("query_2", ["1", "0", "0"]),
    ] {
        assert_eq!(data.column(column), counts, "{column}");
    }
    let about = about.pairs();
    for (key, value) in [
        ("kind", "event_frequency"),
        ("buckets", "3"),
        ("query_1", "Time, outs"),
        ("query_2", "'=started"),
        ("events_in_range", "3"),
        ("events_outside_range", "1"),
        ("events_missing_time", "1"),
        ("events_invalid_time", "1"),
        ("events_unplaced_time", "0"),
    ] {
        assert_eq!(about.get(key).copied(), Some(value), "{key}");
    }

    // The chosen buckets only; the events of the others are counted.
    let chosen = export_with(
        ChartData::EventFrequency {
            frequency: &frequency,
            query_names: &["a", "b"],
        },
        Some(1..3),
        None,
    );
    assert_eq!(chosen.data.column("total"), ["1", "0"]);
    let about = chosen.about.pairs();
    for (key, value) in [
        ("buckets", "2"),
        ("charted_buckets", "3"),
        ("events_in_range", "1"),
        ("events_in_buckets_not_exported", "2"),
        ("events_outside_range", "1"),
    ] {
        assert_eq!(about.get(key).copied(), Some(value), "{key}");
    }

    // A name for every query, or nobody could tell the columns apart.
    let destination = folder.0.join("export");
    let error = export_chart_data(
        &destination,
        &logsy_workspace::ChartExport {
            title: "x",
            sources: &[],
            data: ChartData::EventFrequency {
                frequency: &frequency,
                query_names: &["only one"],
            },
            buckets: None,
            picture: None,
        },
        &CancellationToken::new(),
    )
    .expect_err("one name for two queries");
    assert!(
        matches!(
            error,
            ExportError::QueryNames {
                queries: 2,
                names: 1
            }
        ),
        "{error}"
    );
    assert!(!destination.exists());
}
