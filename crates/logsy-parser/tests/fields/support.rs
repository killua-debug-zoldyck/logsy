//! Shared helpers: profiles, temporary sources and running a field search.

use std::fmt::Display;
use std::ops::ControlFlow;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

use logsy_io::{EncodingChoice, PositionedReader, ReadLimits, detect_source_encoding};
use logsy_model::{CancellationToken, FileGeneration, SourceId};
use logsy_parser::{
    FieldHit, FieldSource, FieldSourceReport, ParserProfile, ProfileLimits, search_field,
};
use logsy_search::{CaseSensitivity, LiteralPattern, Matcher, Query, SearchConfig};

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

/// A sample profile from `tests/fixtures/profiles`.
pub fn fixture_profile(name: &str) -> ParserProfile {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/profiles")
        .join(name);
    profile(&must(std::fs::read_to_string(path), "read fixture profile"))
}

/// A query for exactly `text`.
pub fn literal(text: &str) -> Query {
    Query::from(must(
        Matcher::literal(&LiteralPattern {
            text: text.to_owned(),
            case: CaseSensitivity::Sensitive,
            whole_word: false,
        }),
        "literal",
    ))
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
            "logsy-parser-fields-{}-{name}-{unique}.log",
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

/// Searches `field` with `query` in the files at `paths`, each read with
/// its profile; source ids are 1, 2, … in order.
pub fn search(
    sources: &[(&Path, &ParserProfile)],
    field: &str,
    query: &Query,
    cancel: &CancellationToken,
) -> (Vec<FieldHit>, Vec<FieldSourceReport>) {
    let readers: Vec<_> = sources
        .iter()
        .map(|(path, _)| must(PositionedReader::open(path, ReadLimits::default()), "open"))
        .collect();
    let inputs: Vec<_> = readers
        .iter()
        .zip(sources)
        .zip(1..)
        .map(|((reader, (_, profile)), id)| FieldSource {
            reader,
            encoding: must(
                detect_source_encoding(reader, EncodingChoice::Detect),
                "encoding",
            ),
            profile,
            source: SourceId::from_raw(id),
            generation: FileGeneration::FIRST,
        })
        .collect();
    let mut hits = Vec::new();
    let reports = search_field(
        &inputs,
        field,
        query,
        &SearchConfig::default(),
        cancel,
        |hit| {
            hits.push(hit);
            ControlFlow::Continue(())
        },
    );
    (hits, reports)
}
