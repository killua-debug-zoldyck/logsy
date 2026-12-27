//! Capped, ordered result storage with full match counts, the "showing N of
//! M" notice, deterministic navigation and dense matches.

use std::ops::ControlFlow;

use logsy_model::{ByteOffset, ByteSpan, CancellationToken, SourceId};
use logsy_search::{
    CapNotice, CaseSensitivity, DEFAULT_RESULT_CAP, LiteralPattern, MAX_RESULT_CAP, Matcher, Query,
    ResultCap, SearchConfig, SearchError, SearchMatch, SearchOutcome, SearchProgress,
    SearchResults, SearchSink, SourceMatch, search_path,
};

use crate::support::{TempDir, must};

fn cap(limit: u64) -> ResultCap {
    must(ResultCap::new(limit), "cap")
}

fn span(start: u64, end: u64) -> ByteSpan {
    must(
        ByteSpan::new(ByteOffset::new(start), ByteOffset::new(end)),
        "span",
    )
}

/// A match on line `line` at bytes `start..start + 1` of `source`.
fn at(source: u64, line: u64, start: u64) -> SourceMatch {
    SourceMatch {
        source: SourceId::from_raw(source),
        found: SearchMatch {
            line_number: line,
            line: span(start, start + 10),
            matched: span(start, start + 1),
            pattern: 0,
        },
    }
}

fn offsets(results: &SearchResults) -> Vec<(u64, u64)> {
    results
        .iter()
        .map(|entry| (entry.source.get(), entry.found.matched.start().get()))
        .collect()
}

#[test]
fn result_caps_are_validated() {
    assert_eq!(ResultCap::default().get(), DEFAULT_RESULT_CAP);
    assert_eq!(DEFAULT_RESULT_CAP, 1_000_000);
    assert!(matches!(
        ResultCap::new(0),
        Err(SearchError::InvalidConfig { .. })
    ));
    assert!(matches!(
        ResultCap::new(MAX_RESULT_CAP + 1),
        Err(SearchError::InvalidConfig { .. })
    ));
    assert_eq!(cap(MAX_RESULT_CAP).get(), MAX_RESULT_CAP);
}

#[test]
fn matches_beyond_the_cap_are_counted_and_noticed() {
    let mut results = SearchResults::new(cap(4));
    for start in 0..10 {
        results.insert(at(1, start + 1, start * 10));
    }

    assert_eq!(results.shown(), 4);
    assert_eq!(results.total(), 10);
    assert_eq!(offsets(&results), vec![(1, 0), (1, 10), (1, 20), (1, 30)]);
    let notice = results.notice();
    assert_eq!(
        notice,
        Some(CapNotice {
            shown: 4,
            total: 10
        })
    );
}

#[test]
fn below_the_cap_there_is_no_notice() {
    let mut results = SearchResults::new(cap(4));
    results.insert(at(1, 1, 0));
    assert_eq!(results.notice(), None);
    assert_eq!((results.shown(), results.total()), (1, 1));
}

#[test]
fn the_notice_reads_showing_n_of_m() {
    let notice = CapNotice {
        shown: 1_000_000,
        total: 4_213_550,
    };
    assert_eq!(
        notice.to_string(),
        "showing 1,000,000 of 4,213,550 matches — refine the search"
    );
    assert_eq!(
        CapNotice {
            shown: 4,
            total: 10
        }
        .to_string(),
        "showing 4 of 10 matches — refine the search"
    );
}

#[test]
fn the_kept_matches_do_not_depend_on_arrival_order() {
    // Three sources, each delivering its matches in order, as parallel
    // searches would, but interleaved differently.
    let per_source: Vec<Vec<SourceMatch>> = (1..=3)
        .map(|source| (0..5).map(|k| at(source, k + 1, k * 10)).collect())
        .collect();
    let mut sequential = SearchResults::new(cap(7));
    for entry in per_source.iter().flatten() {
        sequential.insert(*entry);
    }
    let mut interleaved = SearchResults::new(cap(7));
    let mut queues: Vec<_> = [2, 0, 1].map(|source| per_source[source].iter()).into();
    while let Some(entry) = queues.iter_mut().find_map(Iterator::next) {
        interleaved.insert(*entry);
        queues.rotate_left(1);
    }
    let mut reversed_sources = SearchResults::new(cap(7));
    for entry in per_source.iter().rev().flatten() {
        reversed_sources.insert(*entry);
    }

    let expected = vec![(1, 0), (1, 10), (1, 20), (1, 30), (1, 40), (2, 0), (2, 10)];
    for results in [&sequential, &interleaved, &reversed_sources] {
        assert_eq!(offsets(results), expected);
        assert_eq!((results.shown(), results.total()), (7, 15));
    }
}

#[test]
fn navigation_is_ordered_by_source_then_offset() {
    let mut results = SearchResults::new(cap(100));
    for entry in [at(2, 1, 5), at(1, 3, 40), at(1, 1, 0), at(2, 2, 50)] {
        results.insert(entry);
    }
    let source = SourceId::from_raw;

    assert_eq!(results.first(), Some(at(1, 1, 0)));
    assert_eq!(results.last(), Some(at(2, 2, 50)));
    assert_eq!(
        results.next_after(source(1), ByteOffset::new(0)),
        Some(at(1, 3, 40))
    );
    assert_eq!(
        results.next_after(source(1), ByteOffset::new(40)),
        Some(at(2, 1, 5)),
        "continues in the next source"
    );
    assert_eq!(results.next_after(source(2), ByteOffset::new(50)), None);
    assert_eq!(
        results.previous_before(source(2), ByteOffset::new(5)),
        Some(at(1, 3, 40))
    );
    assert_eq!(results.previous_before(source(1), ByteOffset::new(0)), None);
    assert_eq!(
        results.next_after(source(3), ByteOffset::new(0)),
        None,
        "nothing after the last source"
    );
    assert_eq!(results.get(2), Some(at(2, 1, 5)));
    assert_eq!(results.get(4), None);
}

#[test]
fn dense_matches_keep_the_first_cap_and_count_every_match() {
    const LEN: u64 = 4 * 1024 * 1024;
    let dir = TempDir::new("dense");
    let mut contents = vec![b'a'; LEN as usize - 1];
    contents.push(b'\n');
    let path = dir.file("dense.log", &contents);
    let matcher = must(
        Matcher::literal(&LiteralPattern {
            text: "a".to_owned(),
            case: CaseSensitivity::Sensitive,
            whole_word: false,
        }),
        "compile",
    );
    let config = must(SearchConfig::new(64 * 1024, LEN as usize), "config");
    let mut results = SearchResults::new(cap(1000));

    let outcome = must(
        search_path(
            &path,
            &Query::from(matcher.clone()),
            &config,
            &CancellationToken::new(),
            &mut |found| {
                results.insert(SourceMatch {
                    source: SourceId::from_raw(1),
                    found,
                });
                ControlFlow::Continue(())
            },
        ),
        "search",
    );

    let SearchOutcome::Complete(summary) = outcome else {
        panic!("{outcome:?}");
    };
    assert_eq!(summary.matches, LEN - 1);
    assert_eq!(results.total(), LEN - 1);
    assert_eq!(results.shown(), 1000);
    let kept: Vec<u64> = results
        .iter()
        .map(|entry| entry.found.matched.start().get())
        .collect();
    assert_eq!(kept, (0..1000).collect::<Vec<_>>());
    assert_eq!(
        results.notice().map(|notice| notice.to_string()),
        Some("showing 1,000 of 4,194,303 matches — refine the search".to_owned())
    );
}

/// Records progress reports and counts matches.
#[derive(Default)]
struct Recorder {
    progress: Vec<SearchProgress>,
    matches: u64,
}

impl SearchSink for Recorder {
    fn on_match(&mut self, _found: SearchMatch) -> ControlFlow<()> {
        self.matches += 1;
        ControlFlow::Continue(())
    }

    fn on_progress(&mut self, progress: SearchProgress) {
        self.progress.push(progress);
    }
}

#[test]
fn progress_is_reported_while_searching() {
    let dir = TempDir::new("progress");
    let path = dir.file("f.log", &b"line with hit\n".repeat(20_000));
    let matcher = must(
        Matcher::literal(&LiteralPattern {
            text: "hit".to_owned(),
            case: CaseSensitivity::Sensitive,
            whole_word: false,
        }),
        "compile",
    );
    let config = must(SearchConfig::new(16 * 1024, 1024), "config");
    let mut recorder = Recorder::default();

    let outcome = must(
        search_path(
            &path,
            &Query::from(matcher.clone()),
            &config,
            &CancellationToken::new(),
            &mut recorder,
        ),
        "search",
    );

    assert!(matches!(outcome, SearchOutcome::Complete(_)));
    let reports = &recorder.progress;
    assert!(reports.len() >= 10, "{} reports", reports.len());
    assert!(
        reports
            .windows(2)
            .all(|pair| pair[0].searched_bytes < pair[1].searched_bytes
                && pair[0].matches <= pair[1].matches),
        "monotonic"
    );
    let total = 14 * 20_000;
    assert!(reports.iter().all(|report| report.total_bytes == total));
    assert!(reports.iter().all(|report| report.searched_bytes <= total));
    assert_eq!(recorder.matches, 20_000);
}

#[test]
fn a_kept_match_knows_its_index() {
    let mut results = SearchResults::new(cap(4));
    let found = [(2, 1, 5), (1, 3, 40), (1, 1, 0), (3, 1, 0), (3, 2, 20)];
    for (source, line, start) in found {
        results.insert(at(source, line, start));
    }
    for index in 0..results.shown() {
        let entry = results.get(index);
        let place = entry.and_then(|entry| results.position_of(&entry));
        assert_eq!(place, Some(index));
    }
    assert_eq!(results.position_of(&at(3, 2, 20)), None, "beyond the cap");
    assert_eq!(results.position_of(&at(4, 1, 0)), None, "no such source");
}
