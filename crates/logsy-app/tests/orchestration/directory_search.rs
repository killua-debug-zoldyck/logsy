//! A folder searched end to end: the platform walk chooses the
//! files, the search engine searches them in parallel, and the results come
//! back in canonical order with skipped entries and failures reported.

use std::fs;
use std::ops::ControlFlow;
use std::path::PathBuf;
use std::sync::Mutex;

use logsy_model::{CancellationToken, SourceId};
use logsy_platform::{FileMask, WalkOptions, walk_directory};
use logsy_search::{
    CaseSensitivity, LiteralPattern, Matcher, Query, ResultCap, SearchConfig, SearchMatch,
    SearchOutcome, SearchResults, SearchSink, SearchSource, SourceMatch, search_sources,
};

use crate::support::must;

struct Folder(PathBuf);

/// A per-source sink that keeps every match.
struct Collector(Vec<SearchMatch>);

impl SearchSink for Collector {
    fn on_match(&mut self, found: SearchMatch) -> ControlFlow<()> {
        self.0.push(found);
        ControlFlow::Continue(())
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn a_folder_search_walks_masks_and_returns_ordered_results() {
    let folder = Folder(
        std::env::temp_dir().join(format!("logsy-app-folder-search-{}", std::process::id())),
    );
    for (relative, contents) in [
        ("b.log", "ERROR in b\n"),
        ("a.log", "ok\nERROR in a\nERROR again\n"),
        ("nested/c.log", "ERROR in c\n"),
        ("nested/c.log.gz", "ERROR compressed\n"),
        ("notes.txt", "ERROR in notes\n"),
    ] {
        let path = folder.0.join(relative);
        must(
            fs::create_dir_all(must(path.parent().ok_or("parent"), "parent")),
            "mkdir",
        );
        must(fs::write(&path, contents), "write");
    }
    let options = must(
        WalkOptions::new(
            vec![must(FileMask::new("*.log"), "mask")],
            vec![must(FileMask::new("*.gz"), "mask")],
            true,
            100,
        ),
        "options",
    );

    let listing = must(
        walk_directory(&folder.0, &options, &CancellationToken::new()),
        "walk",
    );
    let sources: Vec<SearchSource> = listing
        .files
        .iter()
        .zip(1..)
        .map(|(path, id)| SearchSource {
            id: SourceId::from_raw(id),
            path: path.clone(),
        })
        .collect();
    let query = Query::from(must(
        Matcher::literal(&LiteralPattern {
            text: "ERROR".to_owned(),
            case: CaseSensitivity::Sensitive,
            whole_word: false,
        }),
        "compile",
    ));
    let results = Mutex::new(SearchResults::new(ResultCap::default()));
    let completed = Mutex::new(0);
    search_sources(
        &sources,
        &query,
        &SearchConfig::default(),
        &CancellationToken::new(),
        |_| Collector(Vec::new()),
        |report, collector| {
            if matches!(report.result, Ok(SearchOutcome::Complete(_))) {
                *completed.lock().unwrap() += 1;
            }
            let mut results = results.lock().unwrap();
            for found in collector.0 {
                results.insert(SourceMatch {
                    source: report.id,
                    found,
                });
            }
        },
    );

    let names: Vec<_> = sources
        .iter()
        .map(|source| must(source.path.strip_prefix(&folder.0), "relative").to_owned())
        .collect();
    assert_eq!(
        names,
        vec![
            PathBuf::from("a.log"),
            PathBuf::from("b.log"),
            PathBuf::from("nested").join("c.log")
        ]
    );
    assert_eq!(*completed.lock().unwrap(), 3);
    let results = results.into_inner().unwrap();
    let located: Vec<_> = results
        .iter()
        .map(|entry| (entry.source.get(), entry.found.line_number))
        .collect();
    assert_eq!(located, vec![(1, 2), (1, 3), (2, 1), (3, 1)]);
}
