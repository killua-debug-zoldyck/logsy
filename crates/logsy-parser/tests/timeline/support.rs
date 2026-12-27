//! Shared helpers: logs on disk, profiles, and building a timeline.

use std::collections::BTreeSet;
use std::fmt::Display;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};

use logsy_io::{
    EncodingChoice, PositionedReader, ReadLimits, ResolvedEncoding, detect_source_encoding,
    read_text_prefix,
};
use logsy_model::{CancellationToken, FileGeneration, SourceId};
use logsy_parser::{
    FieldSource, ParserProfile, Placement, ProfileLimits, Query, Severity, TimeRange, TimedSource,
    Timeline, TimelineConfig, TimelineEntry, TimelineFilter, TimelineInput, TimelineOutcome,
    UtcTimestamp, build_timeline,
};
use logsy_search::{LiteralPattern, Matcher};

pub fn must<T, E: Display>(result: Result<T, E>) -> T {
    result.unwrap_or_else(|error| panic!("{error}"))
}

pub fn parse(text: &str) -> ParserProfile {
    must(ParserProfile::parse(text, &ProfileLimits::default()))
}

/// One log file, removed when dropped.
pub struct Log {
    path: PathBuf,
    pub reader: PositionedReader,
    pub encoding: ResolvedEncoding,
    pub id: SourceId,
    pub label: String,
    profile: ParserProfile,
}

impl Drop for Log {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.path);
    }
}

impl Log {
    /// A log of lines `seconds LEVEL text`, where the time is in seconds
    /// since 1970, and of lines without a time, which are their own records.
    pub fn new(id: u64, text: &str) -> Self {
        Self::with_profile(id, text.as_bytes(), Self::profile("every_line"))
    }

    /// The same, with lines without a time attached to the record before
    /// them.
    pub fn grouped(id: u64, text: &str) -> Self {
        Self::with_profile(id, text.as_bytes(), Self::profile("timestamp_boundary"))
    }

    fn profile(boundary: &str) -> ParserProfile {
        parse(&format!(
            "schema_version = 1\nname = \"t\"\n\
             [timestamp]\npattern = '^(?<timestamp>\\S*\\d) '\nformat = \"%s\"\n\
             [severity]\npattern = '^\\S+ (?<severity>[A-Z]+)'\n\
             [multiline]\nstrategy = \"{boundary}\"\n"
        ))
    }

    pub fn with_profile(id: u64, bytes: &[u8], profile: ParserProfile) -> Self {
        static COUNTER: AtomicU32 = AtomicU32::new(0);
        let path = std::env::temp_dir().join(format!(
            "logsy-parser-timeline-{}-{}.log",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::Relaxed)
        ));
        must(std::fs::write(&path, bytes));
        let reader = must(PositionedReader::open(&path, ReadLimits::default()));
        let encoding = must(detect_source_encoding(&reader, EncodingChoice::Detect));
        Self {
            path,
            reader,
            encoding,
            id: SourceId::from_raw(id),
            label: format!("log-{id}"),
            profile,
        }
    }

    pub fn rewrite(&self, text: &str) {
        must(std::fs::write(&self.path, text));
    }

    pub fn input(&self) -> TimelineInput<'_> {
        TimelineInput {
            source: TimedSource {
                source: FieldSource {
                    reader: &self.reader,
                    encoding: self.encoding,
                    profile: &self.profile,
                    source: self.id,
                    generation: FileGeneration::FIRST,
                },
                zone: None,
                reference_year: None,
            },
            label: &self.label,
        }
    }

    /// The text an entry of this log leads back to.
    pub fn text(&self, entry: &TimelineEntry) -> String {
        let span = entry.event().span();
        let read = read_text_prefix(&self.reader, span, self.encoding.encoding, 256 * 1024);
        must(read).text.text().to_owned()
    }
}

pub fn build(logs: &[&Log], filter: &TimelineFilter) -> Timeline {
    build_with(logs, filter, &TimelineConfig::default())
}

pub fn build_with(logs: &[&Log], filter: &TimelineFilter, config: &TimelineConfig) -> Timeline {
    let inputs: Vec<_> = logs.iter().map(|log| log.input()).collect();
    let never = CancellationToken::new();
    match must(build_timeline(&inputs, filter, config, &never, |_| {})) {
        TimelineOutcome::Built(timeline) => timeline,
        TimelineOutcome::Cancelled => panic!("nothing cancelled it"),
    }
}

/// The texts of every entry, in timeline order.
pub fn texts(logs: &[&Log], timeline: &Timeline) -> Vec<String> {
    timeline
        .window(0..timeline.len())
        .iter()
        .map(|entry| {
            let log = logs
                .iter()
                .find(|log| log.id == entry.event().provenance().source());
            must(log.ok_or("unknown source")).text(entry)
        })
        .collect()
}

/// (source, seconds, placement, severity) of every entry.
pub fn rows(timeline: &Timeline) -> Vec<(u64, Option<i64>, Placement, Option<Severity>)> {
    timeline
        .window(0..timeline.len())
        .iter()
        .map(|entry| {
            (
                entry.event().provenance().source().get(),
                entry.timestamp().map(UtcTimestamp::unix_seconds),
                entry.placement(),
                entry.severity(),
            )
        })
        .collect()
}

pub fn at(seconds: i64) -> UtcTimestamp {
    must(UtcTimestamp::from_unix(seconds, 0).ok_or("nanos"))
}

pub fn range(start: i64, end: i64) -> TimeRange {
    must(TimeRange::new(at(start), at(end)))
}

pub fn only(ids: &[u64]) -> Option<BTreeSet<SourceId>> {
    Some(ids.iter().copied().map(SourceId::from_raw).collect())
}

pub fn query(text: &str) -> Query {
    Query::from(must(Matcher::literal(&LiteralPattern {
        text: text.to_owned(),
        ..LiteralPattern::default()
    })))
}
