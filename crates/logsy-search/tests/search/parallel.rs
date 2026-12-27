//! Searching many sources in parallel: the same results as searching
//! them one by one, every time, with per-source failures reported.

use std::ops::ControlFlow;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Mutex, PoisonError};

use log_gen::{Encoding, GeneratorConfig, LineEnding, write_file};
use logsy_io::{OpenFailure, ReadError};
use logsy_model::{CancellationToken, SourceId};
use logsy_search::{
    CaseSensitivity, LiteralPattern, Matcher, Query, ResultCap, SearchConfig, SearchError,
    SearchMatch, SearchOutcome, SearchResults, SearchSink, SearchSource, SourceMatch, SourceReport,
    search_sources,
};

use crate::support::{TempDir, must, search_file};

fn literal(text: &str) -> Matcher {
    must(
        Matcher::literal(&LiteralPattern {
            text: text.to_owned(),
            case: CaseSensitivity::Sensitive,
            whole_word: false,
        }),
        "compile",
    )
}

/// Eight generated files of different sizes and encodings.
fn sources(dir: &TempDir) -> Vec<SearchSource> {
    let encodings = [
        Encoding::Utf8,
        Encoding::Utf16Le,
        Encoding::Utf16Be,
        Encoding::Utf8Bom,
    ];
    (0..8_u64)
        .map(|index| {
            let path = dir.path_of(&format!("app-{index}.log"));
            let config = GeneratorConfig {
                target_bytes: 16 * 1024 * (index + 1),
                seed: index,
                encoding: encodings[index as usize % encodings.len()],
                line_ending: LineEnding::Mixed,
                ..GeneratorConfig::default()
            };
            must(write_file(&config, &path), "generate");
            SearchSource {
                id: SourceId::from_raw(index + 1),
                path,
            }
        })
        .collect()
}

/// A per-source sink that keeps every match.
struct Collector(Vec<SearchMatch>);

impl SearchSink for Collector {
    fn on_match(&mut self, found: SearchMatch) -> ControlFlow<()> {
        self.0.push(found);
        ControlFlow::Continue(())
    }
}

/// Runs a parallel search, collecting every match into capped results and
/// every report, sorted by source.
fn parallel(
    sources: &[SearchSource],
    query: &Query,
    cap: u64,
    token: &CancellationToken,
) -> (SearchResults, Vec<SourceReport>) {
    let results = Mutex::new(SearchResults::new(must(ResultCap::new(cap), "cap")));
    let reports = Mutex::new(Vec::new());
    search_sources(
        sources,
        query,
        &SearchConfig::default(),
        token,
        |_| Collector(Vec::new()),
        |report, collector| {
            let mut results = results.lock().unwrap_or_else(PoisonError::into_inner);
            for found in collector.0 {
                results.insert(SourceMatch {
                    source: report.id,
                    found,
                });
            }
            reports
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .push(report);
        },
    );
    let mut reports = reports.into_inner().unwrap_or_else(PoisonError::into_inner);
    reports.sort_by_key(|report| report.id);
    (
        results.into_inner().unwrap_or_else(PoisonError::into_inner),
        reports,
    )
}

#[test]
fn a_parallel_search_equals_searching_each_source_in_turn() {
    let dir = TempDir::new("parallel");
    let sources = sources(&dir);
    let query = Query::from(literal("ERROR"));
    let mut expected = SearchResults::new(ResultCap::default());
    for source in &sources {
        let (found, _) = search_file(&source.path, &literal("ERROR"), SearchConfig::default());
        for found in found {
            expected.insert(SourceMatch {
                source: source.id,
                found,
            });
        }
    }
    assert!(expected.total() > 20);

    let (results, reports) = parallel(&sources, &query, 1_000_000, &CancellationToken::new());

    assert_eq!(
        results.iter().collect::<Vec<_>>(),
        expected.iter().collect::<Vec<_>>()
    );
    assert_eq!(reports.len(), sources.len(), "one report per source");
    assert!(
        reports
            .iter()
            .all(|report| matches!(report.result, Ok(SearchOutcome::Complete(_))))
    );
}

#[test]
fn capped_parallel_results_are_the_same_on_every_run() {
    let dir = TempDir::new("parallel-cap");
    let sources = sources(&dir);
    let query = Query::from(literal("INFO"));

    let runs: Vec<_> = (0..5)
        .map(|_| {
            let (results, _) = parallel(&sources, &query, 50, &CancellationToken::new());
            (results.iter().collect::<Vec<_>>(), results.total())
        })
        .collect();

    assert_eq!(runs[0].0.len(), 50);
    assert!(runs[0].1 > 50);
    assert!(runs.iter().all(|run| *run == runs[0]));
    assert!(
        runs[0]
            .0
            .iter()
            .all(|entry| entry.source == SourceId::from_raw(1)),
        "the first 50 in canonical order all come from the first source"
    );
}

fn icacls(path: &Path, args: &[&str]) {
    let status = must(
        Command::new("icacls").arg(path).args(args).status(),
        "run icacls",
    );
    assert!(status.success(), "icacls {args:?} failed: {status}");
}

/// Denies everyone read access to a file until dropped, so a failing
/// assertion still leaves the file deletable.
struct DenyRead(PathBuf);

impl DenyRead {
    fn new(path: PathBuf) -> Self {
        icacls(&path, &["/deny", "*S-1-1-0:(R)"]);
        Self(path)
    }
}

impl Drop for DenyRead {
    fn drop(&mut self) {
        icacls(&self.0, &["/remove:d", "*S-1-1-0"]);
    }
}

#[test]
fn a_source_that_cannot_be_opened_is_reported_and_the_others_are_searched() {
    let dir = TempDir::new("parallel-errors");
    let mut sources = sources(&dir);
    let missing: PathBuf = dir.path_of("absent.log");
    sources.push(SearchSource {
        id: SourceId::from_raw(100),
        path: missing,
    });
    let deny = DenyRead::new(sources[2].path.clone());

    let (_, reports) = parallel(
        &sources,
        &Query::from(literal("ERROR")),
        1_000_000,
        &CancellationToken::new(),
    );
    drop(deny);

    let reason = |report: &SourceReport| match &report.result {
        Err(SearchError::Read(ReadError::Open { reason, .. })) => Some(*reason),
        _ => None,
    };
    assert_eq!(reason(&reports[2]), Some(OpenFailure::AccessDenied));
    assert_eq!(reason(&reports[8]), Some(OpenFailure::NotFound));
    let completed = reports
        .iter()
        .filter(|report| matches!(report.result, Ok(SearchOutcome::Complete(_))))
        .count();
    assert_eq!(completed, 7);
}

#[test]
fn a_cancelled_parallel_search_reports_every_source_cancelled() {
    let dir = TempDir::new("parallel-cancel");
    let sources = sources(&dir);
    let token = CancellationToken::new();
    token.cancel();

    let (results, reports) = parallel(&sources, &Query::from(literal("ERROR")), 1000, &token);

    assert_eq!(results.total(), 0);
    assert_eq!(reports.len(), sources.len());
    assert!(
        reports
            .iter()
            .all(|report| matches!(report.result, Ok(SearchOutcome::Cancelled(_))))
    );
}
