//! Shared helpers: logs, a chart basis, and drilling down.

use std::fmt::Display;
use std::ops::ControlFlow;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use logsy_analytics::{
    AggregationLimits, ChartPart, Contributors, DistributionLimits, DrillDownCap, DrillDownOutcome,
    FrozenSources, MetricDefinition, MetricSample, MetricSourceSpec, MetricSpec, TimeBuckets,
    TimedSource, ValueBins, drill_down, extract_metric,
};
use logsy_io::{EncodingChoice, PositionedReader, ReadLimits, detect_source_encoding};
use logsy_model::{CancellationToken, FileGeneration, SourceId};
use logsy_parser::{
    FieldSource, ParserProfile, ProfileLimits, RegexLimits, SearchConfig, TimeRange, UtcTimestamp,
};

pub fn must<T, E: Display>(result: Result<T, E>) -> T {
    result.unwrap_or_else(|error| panic!("{error}"))
}

/// Lines `seconds LEVEL took=N user=U`, with stack traces attached.
pub fn profile() -> ParserProfile {
    must(ParserProfile::parse(
        "schema_version = 1\nname = \"t\"\n\
         [timestamp]\npattern = '^(?<timestamp>\\d+) '\nformat = \"%s\"\n\
         [severity]\npattern = '(?<severity>INFO|WARN|ERROR|LOUD)'\n\
         [[fields]]\nname = \"took\"\npattern = 'took=(?<took>\\S+)'\ntype = \"integer\"\n\
         [[fields]]\nname = \"user\"\npattern = 'user=(?<user>\\S+)'\n\
         [multiline]\nstrategy = \"timestamp_boundary\"\n",
        &ProfileLimits::default(),
    ))
}

pub struct Log {
    pub path: PathBuf,
    pub reader: PositionedReader,
}

impl Drop for Log {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.path);
    }
}

impl Log {
    pub fn new(text: &str) -> Self {
        static COUNTER: AtomicU32 = AtomicU32::new(0);
        let path = std::env::temp_dir().join(format!(
            "logsy-analytics-drill-{}-{}.log",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::Relaxed)
        ));
        must(std::fs::write(&path, text));
        let reader = must(PositionedReader::open(&path, ReadLimits::default()));
        Self { path, reader }
    }
}

/// The logs as inputs with ids 1, 2, …
pub fn inputs<'a>(logs: &'a [&Log], profile: &'a ParserProfile) -> Vec<TimedSource<'a>> {
    logs.iter()
        .zip(1..)
        .map(|(log, id)| TimedSource {
            source: FieldSource {
                reader: &log.reader,
                encoding: must(detect_source_encoding(&log.reader, EncodingChoice::Detect)),
                profile,
                source: SourceId::from_raw(id),
                generation: FileGeneration::FIRST,
            },
            zone: None,
            reference_year: None,
        })
        .collect()
}

/// Drills down into `part`, which the chart says has `expected` records.
pub fn drill(
    basis: &FrozenSources,
    inputs: &[TimedSource<'_>],
    part: &ChartPart<'_>,
    expected: u64,
    cap: usize,
) -> DrillDownOutcome {
    must(drill_down(
        basis,
        inputs,
        part,
        expected,
        must(DrillDownCap::new(cap)),
        &SearchConfig::default(),
        &CancellationToken::new(),
    ))
}

/// The records of `part`, which must be found.
pub fn records(
    basis: &FrozenSources,
    inputs: &[TimedSource<'_>],
    part: &ChartPart<'_>,
    expected: u64,
) -> Contributors {
    match drill(basis, inputs, part, expected, 10_000) {
        DrillDownOutcome::Found(found) => {
            assert_eq!(found.total, expected);
            assert_eq!(found.records.len() as u64, expected);
            assert_eq!(found.notice(), None);
            found
        }
        other => panic!("{other:?}"),
    }
}

/// (source, line) of every record.
pub fn lines(found: &Contributors) -> Vec<(u64, u64)> {
    found
        .records
        .iter()
        .map(|event| (event.provenance().source().get(), event.lines().first()))
        .collect()
}

pub fn took() -> MetricDefinition {
    must(MetricDefinition::new(
        &MetricSpec {
            name: "took".to_owned(),
            source: MetricSourceSpec::Field {
                name: "took".to_owned(),
            },
            value_type: None,
            unit: None,
        },
        &RegexLimits::default(),
    ))
}

/// Every sample of `metric`, as a chart reads them.
pub fn samples(inputs: &[TimedSource<'_>], metric: &MetricDefinition) -> Vec<MetricSample> {
    let mut samples = Vec::new();
    extract_metric(
        inputs,
        metric,
        &SearchConfig::default(),
        &CancellationToken::new(),
        |sample| {
            samples.push(sample);
            ControlFlow::Continue(())
        },
    );
    samples
}

pub fn at(seconds: i64) -> UtcTimestamp {
    must(UtcTimestamp::from_unix(seconds, 0).ok_or("nanos"))
}

pub fn range(start: i64, end: i64) -> TimeRange {
    must(TimeRange::new(at(start), at(end)))
}

pub fn buckets(start: i64, end: i64, width: u64) -> TimeBuckets {
    must(TimeBuckets::new(
        at(start),
        at(end),
        Duration::from_secs(width),
        &AggregationLimits::default(),
    ))
}

pub fn bins(lower: f64, upper: f64, count: usize) -> ValueBins {
    must(ValueBins::new(
        lower,
        upper,
        count,
        &DistributionLimits::default(),
    ))
}

/// A log of 2,000 records over 200 seconds, with every kind of irregularity:
/// stack traces, missing and invalid values and levels, no time, and values
/// and times on the edges of buckets and bins.
pub fn varied(seed: u64) -> String {
    let mut text = String::from("a head without a time took=5\n");
    for n in 0..2_000_u64 {
        let mixed = (n + seed).wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 40;
        let level = ["INFO", "WARN", "ERROR", "LOUD", "info"][(mixed % 5) as usize];
        let took = match mixed % 7 {
            0 => String::new(),
            1 => " took=oops".to_owned(),
            2 => format!(" took={}", mixed % 11 * 10),
            _ => format!(" took={}", mixed % 130),
        };
        text.push_str(&format!(
            "{} {level}{took} user=u{}\n",
            1_000 + n / 10,
            mixed % 6
        ));
        if mixed.is_multiple_of(13) {
            text.push_str("  at somewhere took=77\n");
        }
        if mixed.is_multiple_of(17) {
            // A level that is not on the first line is not the event's.
            text.push_str(&format!("{} no level\n  caused by ERROR\n", 1_000 + n / 10));
        }
    }
    text
}
