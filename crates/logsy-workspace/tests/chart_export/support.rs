//! Shared helpers: temporary folders, samples, sources and exporting.

use std::fmt::Display;
use std::fs;
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use logsy_analytics::{AggregationLimits, MetricCounts, MetricSample, MetricValue, TimeBuckets};
use logsy_model::{
    ByteOffset, ByteSpan, CancellationToken, EventRef, FileGeneration, LineRange, Provenance,
    SourceId,
};
use logsy_parser::{
    ParsedTimestamp, ParserProfile, ProfileLimits, TimestampNormalizer, UtcTimestamp,
};
use logsy_workspace::{
    ChartData, ChartExport, ChartPicture, ChartSource, ExportOutcome, SourceCoverage,
    export_chart_data,
};

use crate::csv_reader::Table;

pub fn must<T, E: Display>(result: Result<T, E>) -> T {
    result.unwrap_or_else(|error| panic!("{error}"))
}

/// A temporary folder, removed when dropped.
pub struct Folder(pub PathBuf);

impl Folder {
    pub fn new() -> Self {
        static COUNTER: AtomicU32 = AtomicU32::new(0);
        let path = std::env::temp_dir().join(format!(
            "logsy-workspace-charts-{}-{}",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::Relaxed)
        ));
        must(fs::create_dir(&path));
        Self(path)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// 2026-03-01 09:15:00 UTC plus `millis`.
pub fn at(millis: i64) -> UtcTimestamp {
    let nanos = u32::try_from(millis.rem_euclid(1000)).unwrap_or(0) * 1_000_000;
    must(UtcTimestamp::from_unix(1_772_356_500 + millis.div_euclid(1000), nanos).ok_or("time"))
}

pub fn buckets(end_ms: i64, width_ms: u64) -> TimeBuckets {
    must(TimeBuckets::new(
        at(0),
        at(end_ms),
        Duration::from_millis(width_ms),
        &AggregationLimits::default(),
    ))
}

/// The sample of line `line` of source 4, generation 2: 100 bytes a line,
/// the value in the bytes 10 to 12 of it.
pub fn sample(millis: i64, value: MetricValue, line: u64) -> MetricSample {
    let start = (line - 1) * 100;
    let span = |from, to| must(ByteSpan::new(ByteOffset::new(from), ByteOffset::new(to)));
    MetricSample {
        event: EventRef::new(
            Provenance::new(
                SourceId::from_raw(4),
                FileGeneration::from_raw(2),
                span(start, start + 99),
            ),
            must(LineRange::new(line, 1)),
        ),
        timestamp: must(
            TimestampNormalizer::new(None, None).normalize(ParsedTimestamp::Utc(at(millis))),
        ),
        value,
        value_span: span(start + 10, start + 12),
    }
}

pub fn profile() -> ParserProfile {
    must(ParserProfile::parse(
        "schema_version = 1\nname = \"t\"\n\
         [timestamp]\npattern = '^(?<timestamp>\\d{4}-\\d{2}-\\d{2} \\d{2}:\\d{2}:\\d{2})'\n\
         format = \"%Y-%m-%d %H:%M:%S\"\ntimezone = \"UTC\"\n\
         [severity]\npattern = '^\\S+ \\S+ (?<severity>[A-Z]+)'\n\
         [[fields]]\nname = \"user\"\npattern = 'user=(?<user>.+)$'\n",
        &ProfileLimits::default(),
    ))
}

pub const COUNTS: MetricCounts = MetricCounts {
    records: 100,
    samples: 90,
    missing_values: 4,
    invalid_values: 3,
    missing_timestamps: 2,
    invalid_timestamps: 1,
    unplaced_timestamps: 0,
    truncated: 5,
};

/// Exports `data` and returns its data table and its description.
pub fn export(data: ChartData<'_>) -> (Table, Table) {
    let exported = export_with(data, None, None);
    assert_eq!(exported.picture, None);
    (exported.data, exported.about)
}

/// What an export wrote.
pub struct Exported {
    pub data: Table,
    pub about: Table,
    /// The bytes of `chart.png`, if there is one.
    pub picture: Option<Vec<u8>>,
}

/// Exports the buckets `buckets` of `data`, with `picture`.
pub fn export_with(
    data: ChartData<'_>,
    buckets: Option<Range<usize>>,
    picture: Option<ChartPicture<'_>>,
) -> Exported {
    let folder = Folder::new();
    let destination = folder.0.join("export");
    let sources = [ChartSource {
        id: SourceId::from_raw(4),
        path: Path::new(r"C:\logs\app, main.log"),
        coverage: SourceCoverage::Complete,
    }];
    let export = ChartExport {
        title: "Queue",
        sources: &sources,
        data,
        buckets,
        picture,
    };
    let outcome = must(export_chart_data(
        &destination,
        &export,
        &CancellationToken::new(),
    ));
    let table = |name| Table::parse(&must(fs::read_to_string(destination.join(name))));
    let (data, about) = (table("data.csv"), table("about.csv"));
    let ExportOutcome::Completed(summary) = outcome else {
        panic!("nothing cancelled it");
    };
    assert_eq!(summary.records, data.rows.len() as u64);
    assert_eq!(
        summary.bytes,
        must(fs::metadata(destination.join("data.csv"))).len()
    );
    assert_eq!(about.header, ["key", "value"]);
    let last: Vec<_> = about
        .rows
        .iter()
        .rev()
        .take(2)
        .map(|row| row[0].as_str())
        .collect();
    assert_eq!(last, ["complete", "rows"], "the last rows, after the files");
    let picture = destination.join("chart.png");
    let picture = picture.exists().then(|| must(fs::read(picture)));
    Exported {
        data,
        about,
        picture,
    }
}
