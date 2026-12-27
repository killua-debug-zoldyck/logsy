//! Shared helpers: temporary sources, profiles and running the grouping.

use std::fmt::Display;
use std::ops::ControlFlow;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

use logsy_index::LineStream;
use logsy_io::{
    EncodingChoice, PositionedReader, ReadLimits, ResolvedEncoding, detect_source_encoding,
};
use logsy_model::{CancellationToken, FileGeneration, SourceId};
use logsy_parser::{GroupingOutcome, LogicalRecord, ParserProfile, ProfileLimits, group_records};

/// Unwraps a setup step, naming it in the panic. Helpers are not `#[test]`
/// functions, so Clippy's test exemption for `unwrap` does not cover them.
pub fn must<T, E: Display>(result: Result<T, E>, step: &str) -> T {
    result.unwrap_or_else(|error| panic!("{step}: {error}"))
}

/// A sample profile from `tests/fixtures/profiles`.
pub fn fixture_profile(name: &str) -> ParserProfile {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/profiles")
        .join(name);
    let text = must(std::fs::read_to_string(path), "read fixture profile");
    must(
        ParserProfile::parse(&text, &ProfileLimits::default()),
        "parse profile",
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
            "logsy-parser-grouping-{}-{name}-{unique}.log",
            std::process::id()
        ));
        if path.exists() {
            must(std::fs::remove_file(&path), "clear temp file");
        }
        Self { path }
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

/// The source with `bytes`, its records and the outcome.
pub struct Grouped {
    pub bytes: Vec<u8>,
    pub encoding: ResolvedEncoding,
    pub records: Vec<LogicalRecord>,
    pub outcome: GroupingOutcome,
}

/// Groups the file at `path` with `profile`.
pub fn group_file(path: &Path, profile: &ParserProfile, cancel: &CancellationToken) -> Grouped {
    let reader = must(PositionedReader::open(path, ReadLimits::default()), "open");
    let encoding = must(
        detect_source_encoding(&reader, EncodingChoice::Detect),
        "encoding",
    );
    let mut stream = must(
        LineStream::new(&reader, encoding, 4096, 64 * 1024),
        "stream",
    );
    let mut records = Vec::new();
    let outcome = must(
        group_records(
            &mut stream,
            encoding.encoding,
            profile,
            SourceId::from_raw(1),
            FileGeneration::FIRST,
            cancel,
            |record| {
                records.push(record);
                ControlFlow::Continue(())
            },
        ),
        "group",
    );
    Grouped {
        bytes: must(std::fs::read(path), "read source"),
        encoding,
        records,
        outcome,
    }
}

/// Groups `bytes` written to a temporary file.
pub fn group_bytes(bytes: &[u8], profile: &ParserProfile) -> Grouped {
    let path = TempPath::new("bytes");
    must(std::fs::write(path.path(), bytes), "write source");
    group_file(path.path(), profile, &CancellationToken::new())
}

/// A record as `((span start, span end), (first line, line count), headless)`.
pub type RecordSummary = ((u64, u64), (u64, u64), bool);

/// Each record's byte span, line range and headless flag.
pub fn summary(records: &[LogicalRecord]) -> Vec<RecordSummary> {
    records
        .iter()
        .map(|record| {
            let span = record.event().span();
            let lines = record.event().lines();
            (
                (span.start().get(), span.end().get()),
                (lines.first(), lines.count()),
                record.is_headless(),
            )
        })
        .collect()
}
