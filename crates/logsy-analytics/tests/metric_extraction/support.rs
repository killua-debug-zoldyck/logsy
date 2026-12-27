//! Shared helpers: temporary sources, profiles, metrics and running an
//! extraction.

use std::fmt::Display;
use std::ops::ControlFlow;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

use logsy_analytics::{
    MetricDefinition, MetricSample, MetricSourceReport, MetricSourceSpec, MetricSpec, TimedSource,
    extract_metric,
};
use logsy_io::{EncodingChoice, PositionedReader, ReadLimits, detect_source_encoding};
use logsy_model::{CancellationToken, FileGeneration, SourceId};
use logsy_parser::{
    FieldSource, ParserProfile, ProfileLimits, RegexLimits, SearchConfig, SourceTimeZone,
};

/// Unwraps a setup step, naming it in the panic. Helpers are not `#[test]`
/// functions, so Clippy's test exemption for `unwrap` does not cover them.
pub fn must<T, E: Display>(result: Result<T, E>, step: &str) -> T {
    result.unwrap_or_else(|error| panic!("{step}: {error}"))
}

/// Parses a profile, which must be valid.
pub fn profile(text: &str) -> ParserProfile {
    must(
        ParserProfile::parse(text, &ProfileLimits::default()),
        "parse profile",
    )
}

/// A profile for `2026-03-01 09:15:00.000 INFO ... ProcessingTime=12ms`
/// lines in UTC, stack traces attached, with an integer field
/// `processing_time` and a float field `ratio`.
pub fn timed_profile() -> ParserProfile {
    profile(
        "schema_version = 1\nname = \"timed\"\n\
         [timestamp]\npattern = '^(?<timestamp>\\d{4}-\\d{2}-\\d{2} \\d{2}:\\d{2}:\\d{2}\\.\\d{3})'\n\
         format = \"%Y-%m-%d %H:%M:%S.%f\"\ntimezone = \"UTC\"\n\
         [[fields]]\nname = \"processing_time\"\npattern = 'ProcessingTime=(?<processing_time>\\S+)ms'\ntype = \"integer\"\nunit = \"ms\"\n\
         [[fields]]\nname = \"ratio\"\npattern = 'ratio=(?<ratio>\\S+)'\ntype = \"float\"\n\
         [multiline]\nstrategy = \"timestamp_boundary\"\n",
    )
}

/// A metric read from the profile field `field`.
pub fn field_metric(field: &str) -> MetricDefinition {
    must(
        MetricDefinition::new(
            &MetricSpec {
                name: "m".to_owned(),
                source: MetricSourceSpec::Field {
                    name: field.to_owned(),
                },
                value_type: None,
                unit: None,
            },
            &RegexLimits::default(),
        ),
        "define field metric",
    )
}

/// A metric read from a named capture.
pub fn capture_metric(pattern: &str, group: &str, value_type: &str) -> MetricDefinition {
    must(
        MetricDefinition::new(
            &MetricSpec {
                name: "m".to_owned(),
                source: MetricSourceSpec::Capture {
                    pattern: pattern.to_owned(),
                    group: group.to_owned(),
                },
                value_type: Some(value_type.to_owned()),
                unit: None,
            },
            &RegexLimits::default(),
        ),
        "define capture metric",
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
            "logsy-analytics-metrics-{}-{name}-{unique}.log",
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

/// One source to extract from: its file, profile and optional zone.
pub struct Source<'a> {
    pub path: &'a Path,
    pub profile: &'a ParserProfile,
    pub zone: Option<&'a SourceTimeZone>,
    pub read_limits: ReadLimits,
}

impl<'a> Source<'a> {
    pub fn new(path: &'a Path, profile: &'a ParserProfile) -> Self {
        Self {
            path,
            profile,
            zone: None,
            read_limits: ReadLimits::default(),
        }
    }
}

/// Extracts `metric` from `sources` (ids 1, 2, … in order) with the
/// default line-reading configuration, collecting every sample;
/// `stop_after` stops the extraction after that many.
pub fn extract(
    sources: &[Source<'_>],
    metric: &MetricDefinition,
    cancel: &CancellationToken,
    stop_after: Option<usize>,
) -> (Vec<MetricSample>, Vec<MetricSourceReport>) {
    extract_with(
        sources,
        metric,
        &SearchConfig::default(),
        cancel,
        stop_after,
    )
}

/// As [`extract`], reading lines with `config`.
pub fn extract_with(
    sources: &[Source<'_>],
    metric: &MetricDefinition,
    config: &SearchConfig,
    cancel: &CancellationToken,
    stop_after: Option<usize>,
) -> (Vec<MetricSample>, Vec<MetricSourceReport>) {
    let readers: Vec<_> = sources
        .iter()
        .map(|source| {
            must(
                PositionedReader::open(source.path, source.read_limits),
                "open",
            )
        })
        .collect();
    let inputs: Vec<_> = readers
        .iter()
        .zip(sources)
        .zip(1..)
        .map(|((reader, source), id)| TimedSource {
            source: FieldSource {
                reader,
                encoding: must(
                    detect_source_encoding(reader, EncodingChoice::Detect),
                    "encoding",
                ),
                profile: source.profile,
                source: SourceId::from_raw(id),
                generation: FileGeneration::FIRST,
            },
            zone: source.zone,
            reference_year: None,
        })
        .collect();
    let mut samples = Vec::new();
    let reports = extract_metric(&inputs, metric, config, cancel, |sample| {
        samples.push(sample);
        if stop_after.is_some_and(|limit| samples.len() >= limit) {
            ControlFlow::Break(())
        } else {
            ControlFlow::Continue(())
        }
    });
    (samples, reports)
}

/// The bytes of `path` in `span`.
pub fn bytes_at(path: &Path, span: logsy_model::ByteSpan) -> Vec<u8> {
    let bytes = must(std::fs::read(path), "read source");
    let start = must(usize::try_from(span.start().get()), "start");
    let end = must(usize::try_from(span.end().get()), "end");
    bytes[start..end].to_vec()
}
