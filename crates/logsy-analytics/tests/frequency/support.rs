//! Shared helpers: temporary sources, a profile, queries and running a
//! frequency count.

use std::fmt::Display;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use logsy_analytics::{
    AggregationLimits, EventExtent, EventFrequency, FrequencySourceReport, TimeBuckets,
    TimedSource, count_events, event_extent,
};
use logsy_io::{EncodingChoice, PositionedReader, ReadLimits, detect_source_encoding};
use logsy_model::{CancellationToken, FileGeneration, SourceId};
use logsy_parser::{
    FieldSource, ParserProfile, ProfileLimits, Query, SearchConfig, UntimedCounts, UtcTimestamp,
};
use logsy_search::{CaseSensitivity, LiteralPattern, Matcher};

/// Unwraps a setup step, naming it in the panic. Helpers are not `#[test]`
/// functions, so Clippy's test exemption for `unwrap` does not cover them.
pub fn must<T, E: Display>(result: Result<T, E>, step: &str) -> T {
    result.unwrap_or_else(|error| panic!("{step}: {error}"))
}

/// A profile for `2026-03-01 09:15:00.000 LEVEL message` in UTC, stack
/// traces attached.
pub fn profile() -> ParserProfile {
    must(
        ParserProfile::parse(
            "schema_version = 1\nname = \"f\"\n\
             [timestamp]\npattern = '^(?<timestamp>\\d{4}-\\d{2}-\\d{2} \\d{2}:\\d{2}:\\d{2}\\.\\d{3})'\n\
             format = \"%Y-%m-%d %H:%M:%S.%f\"\ntimezone = \"UTC\"\n\
             [severity]\npattern = '^\\S+ \\S+ (?<severity>[A-Za-z]+)'\n\
             [multiline]\nstrategy = \"timestamp_boundary\"\n",
            &ProfileLimits::default(),
        ),
        "profile",
    )
}

fn matcher(text: &str) -> Matcher {
    must(
        Matcher::literal(&LiteralPattern {
            text: text.to_owned(),
            case: CaseSensitivity::Sensitive,
            whole_word: false,
        }),
        "literal",
    )
}

/// A query for lines containing `include` and none of `exclude`.
pub fn query(include: &str, exclude: &[&str]) -> Query {
    must(
        Query::new(
            vec![matcher(include)],
            exclude.iter().map(|text| matcher(text)).collect(),
        ),
        "query",
    )
}

/// 2026-03-01 09:15:00 UTC plus `seconds`.
pub fn at(seconds: i64) -> UtcTimestamp {
    must(
        UtcTimestamp::from_unix(1_772_356_500 + seconds, 0).ok_or("out of range"),
        "instant",
    )
}

/// Buckets of `width` seconds from 09:15:00 to `end` seconds after it.
pub fn buckets(end: i64, width: u64) -> TimeBuckets {
    must(
        TimeBuckets::new(
            at(0),
            at(end),
            Duration::from_secs(width),
            &AggregationLimits::default(),
        ),
        "buckets",
    )
}

/// A path under the system temp directory that does not exist yet; the
/// file is removed when dropped.
pub struct TempPath {
    path: PathBuf,
}

impl TempPath {
    pub fn new(name: &str) -> Self {
        static COUNTER: AtomicU32 = AtomicU32::new(0);
        let unique = COUNTER.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "logsy-analytics-frequency-{}-{name}-{unique}.log",
            std::process::id()
        ));
        if path.exists() {
            must(std::fs::remove_file(&path), "clear temp file");
        }
        Self { path }
    }

    pub fn with_bytes(name: &str, bytes: &[u8]) -> Self {
        let path = Self::new(name);
        must(std::fs::write(&path.path, bytes), "write source");
        path
    }

    pub fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TempPath {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.path);
    }
}

/// Opens the files at `paths` and hands them, as sources 1, 2, …, each read
/// with its profile, to `read`.
fn with_inputs<T>(
    sources: &[(&Path, &ParserProfile)],
    read: impl FnOnce(&[TimedSource<'_>]) -> T,
) -> T {
    let readers: Vec<_> = sources
        .iter()
        .map(|(path, _)| must(PositionedReader::open(path, ReadLimits::default()), "open"))
        .collect();
    let inputs: Vec<_> = readers
        .iter()
        .zip(sources)
        .zip(1..)
        .map(|((reader, (_, profile)), id)| TimedSource {
            source: FieldSource {
                reader,
                encoding: must(
                    detect_source_encoding(reader, EncodingChoice::Detect),
                    "encoding",
                ),
                profile,
                source: SourceId::from_raw(id),
                generation: FileGeneration::FIRST,
            },
            zone: None,
            reference_year: None,
        })
        .collect();
    read(&inputs)
}

/// Counts the events of the files at `paths` (ids 1, 2, …), each read
/// with its profile.
pub fn count(
    sources: &[(&Path, &ParserProfile)],
    buckets: TimeBuckets,
    queries: &[Query],
    cancel: &CancellationToken,
) -> (EventFrequency, Vec<FrequencySourceReport>) {
    count_with_progress(sources, buckets, queries, cancel, |_| {})
}

/// The same, telling `on_progress` the bytes read.
pub fn count_with_progress(
    sources: &[(&Path, &ParserProfile)],
    buckets: TimeBuckets,
    queries: &[Query],
    cancel: &CancellationToken,
    on_progress: impl FnMut(u64),
) -> (EventFrequency, Vec<FrequencySourceReport>) {
    with_inputs(sources, |inputs| {
        count_events(
            inputs,
            buckets,
            queries,
            &SearchConfig::default(),
            cancel,
            on_progress,
        )
    })
}

/// The first and last placed instant of the files at `paths`, telling
/// `on_progress` the bytes read.
pub fn extent(
    sources: &[(&Path, &ParserProfile)],
    cancel: &CancellationToken,
    on_progress: impl FnMut(u64),
) -> (Option<EventExtent>, Vec<FrequencySourceReport>) {
    let (found, _, reports) = extent_and_untimed(sources, cancel, on_progress);
    (found, reports)
}

/// As [`extent`], with the events that have no place on the timeline.
pub fn extent_and_untimed(
    sources: &[(&Path, &ParserProfile)],
    cancel: &CancellationToken,
    on_progress: impl FnMut(u64),
) -> (
    Option<EventExtent>,
    UntimedCounts,
    Vec<FrequencySourceReport>,
) {
    with_inputs(sources, |inputs| {
        event_extent(inputs, &SearchConfig::default(), cancel, on_progress)
    })
}
