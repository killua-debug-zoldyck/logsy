//! Shared helpers: temporary files, `log-gen` fixtures and running a search.

use std::fmt::Display;
use std::fs;
use std::ops::{ControlFlow, Range};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

use log_gen::{Encoding, GeneratorConfig, LineEnding, write_file};
use logsy_io::{EncodingChoice, PositionedReader, ReadLimits, detect_source_encoding};
use logsy_model::CancellationToken;
use logsy_search::{
    Matcher, Query, SearchConfig, SearchMatch, SearchOutcome, search_path, search_source,
};

/// Unwraps a setup step, naming it in the panic. Helpers are not `#[test]`
/// functions, so Clippy's test exemption for `unwrap` does not cover them.
pub fn must<T, E: Display>(result: Result<T, E>, step: &str) -> T {
    result.unwrap_or_else(|error| panic!("{step}: {error}"))
}

/// A fresh directory under the system temp directory, removed when dropped.
pub struct TempDir {
    path: PathBuf,
}

impl TempDir {
    pub fn new(name: &str) -> Self {
        static COUNTER: AtomicU32 = AtomicU32::new(0);
        let unique = COUNTER.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "logsy-search-test-{}-{name}-{unique}",
            std::process::id()
        ));
        if path.exists() {
            must(fs::remove_dir_all(&path), "clear temp dir");
        }
        must(fs::create_dir_all(&path), "create temp dir");
        Self { path }
    }

    /// Where a file called `name` would be, without creating it.
    pub fn path_of(&self, name: &str) -> PathBuf {
        self.path.join(name)
    }

    pub fn file(&self, name: &str, contents: &[u8]) -> PathBuf {
        let path = self.path.join(name);
        must(fs::write(&path, contents), "write file");
        path
    }

    /// A `log-gen` file and its bytes.
    pub fn generated(
        &self,
        encoding: Encoding,
        line_ending: LineEnding,
        target_bytes: u64,
    ) -> (PathBuf, Vec<u8>) {
        let path = self.path.join("generated.log");
        let config = GeneratorConfig {
            target_bytes,
            seed: 11,
            encoding,
            line_ending,
            partial_final_record: true,
            ..GeneratorConfig::default()
        };
        must(write_file(&config, &path), "generate");
        let bytes = must(fs::read(&path), "read fixture");
        (path, bytes)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

pub fn reader(path: &Path) -> PositionedReader {
    must(
        PositionedReader::open(path, ReadLimits::default()),
        "open reader",
    )
}

/// Every match `matcher` finds in `text`, as text byte ranges.
pub fn matches_in(matcher: &Matcher, text: &str) -> Vec<Range<usize>> {
    let mut found = Vec::new();
    let flow = matcher.for_each_match(text, |range| {
        found.push(range);
        ControlFlow::<()>::Continue(())
    });
    assert!(flow.is_continue());
    found
}

/// Searches the whole source at `path`, in the encoding its byte order mark
/// gives, and returns every match and the outcome.
pub fn search_file(
    path: &Path,
    matcher: &Matcher,
    config: SearchConfig,
) -> (Vec<SearchMatch>, SearchOutcome) {
    let reader = reader(path);
    let encoding = must(
        detect_source_encoding(&reader, EncodingChoice::Detect),
        "detect",
    );
    let mut found = Vec::new();
    let outcome = must(
        search_source(
            &reader,
            encoding,
            &Query::from(matcher.clone()),
            &config,
            &CancellationToken::new(),
            &mut |found_match| {
                found.push(found_match);
                ControlFlow::Continue(())
            },
        ),
        "search",
    );
    (found, outcome)
}

/// Every match of `query` in the source at `path`, with the default
/// configuration.
pub fn search_query(path: &Path, query: &Query) -> Vec<SearchMatch> {
    let mut found = Vec::new();
    let outcome = must(
        search_path(
            path,
            query,
            &SearchConfig::default(),
            &CancellationToken::new(),
            &mut |found_match| {
                found.push(found_match);
                ControlFlow::Continue(())
            },
        ),
        "search",
    );
    assert!(matches!(outcome, SearchOutcome::Complete(_)), "{outcome:?}");
    found
}
