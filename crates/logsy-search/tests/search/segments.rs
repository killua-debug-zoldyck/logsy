//! Searching one source in parallel segments: exactly the matches, order,
//! counts and outcome of a search in one segment, wherever the segment
//! boundaries fall, and stopping, cancelling and failing as one thread
//! would.

use std::fs::{self, OpenOptions};
use std::ops::ControlFlow;
use std::path::Path;
use std::time::{Duration, Instant};

use log_gen::{Encoding, GeneratorConfig, LineEnding, write_file};
use logsy_index::IndexError;
use logsy_io::{EncodingChoice, detect_source_encoding};
use logsy_model::{CancellationToken, SourceId};
use logsy_search::{
    CaseSensitivity, LiteralPattern, MAX_SEGMENT_LEN, Matcher, Query, RegexLimits, RegexPattern,
    SearchConfig, SearchError, SearchMatch, SearchOutcome, SearchProgress, SearchSink,
    SearchSource, SourceReport, search_source, search_sources,
};

use crate::support::{TempDir, must, reader};

fn literal(text: &str, case: CaseSensitivity) -> Matcher {
    must(
        Matcher::literal(&LiteralPattern {
            text: text.to_owned(),
            case,
            whole_word: false,
        }),
        "literal",
    )
}

fn regex(pattern: &str) -> Matcher {
    must(
        Matcher::regex(
            &RegexPattern {
                pattern: pattern.to_owned(),
                case: CaseSensitivity::Sensitive,
            },
            &RegexLimits::default(),
        ),
        "regex",
    )
}

fn queries() -> Vec<Query> {
    vec![
        literal("INFO", CaseSensitivity::Sensitive).into(),
        literal("zürich", CaseSensitivity::Insensitive).into(),
        regex(r"東.|\d{3}").into(),
        regex("x*").into(),
        must(
            Query::new(
                vec![literal("o", CaseSensitivity::Sensitive), regex("東京")],
                vec![literal("ERROR", CaseSensitivity::Sensitive)],
            ),
            "query",
        ),
    ]
}

fn config(chunk_len: usize, max_line_len: usize, segment_len: usize) -> SearchConfig {
    must(
        must(SearchConfig::new(chunk_len, max_line_len), "config").with_segment_len(segment_len),
        "segment length",
    )
}

/// Every match, every progress report and the outcome of one search.
#[derive(Default)]
struct Run {
    matches: Vec<SearchMatch>,
    progress: Vec<SearchProgress>,
    stop_after: Option<usize>,
}

impl SearchSink for Run {
    fn on_match(&mut self, found: SearchMatch) -> ControlFlow<()> {
        self.matches.push(found);
        if self.stop_after == Some(self.matches.len()) {
            ControlFlow::Break(())
        } else {
            ControlFlow::Continue(())
        }
    }

    fn on_progress(&mut self, progress: SearchProgress) {
        self.progress.push(progress);
    }
}

fn search(path: &Path, query: &Query, config: &SearchConfig, run: &mut Run) -> SearchOutcome {
    let reader = reader(path);
    let encoding = must(
        detect_source_encoding(&reader, EncodingChoice::Detect),
        "detect",
    );
    must(
        search_source(
            &reader,
            encoding,
            query,
            config,
            &CancellationToken::new(),
            run,
        ),
        "search",
    )
}

fn assert_progress_grows(progress: &[SearchProgress], total: u64) {
    for pair in progress.windows(2) {
        assert!(pair[0].searched_bytes < pair[1].searched_bytes, "{pair:?}");
        assert!(pair[0].matches <= pair[1].matches, "{pair:?}");
    }
    assert!(
        progress
            .iter()
            .all(|report| report.total_bytes == total && report.searched_bytes <= total)
    );
}

/// Searches `path` in one segment and in segments of every length given,
/// with every query, and checks that the matches and outcome are the same,
/// also when the sink stops after a few matches.
fn assert_segments_agree(
    name: &str,
    path: &Path,
    chunk_len: usize,
    max_line_len: usize,
    lengths: &[usize],
) {
    let total = must(fs::metadata(path), "metadata").len();
    let mut compared = 0;
    for (number, query) in queries().iter().enumerate() {
        let mut whole = Run::default();
        let expected = search(
            path,
            query,
            &config(chunk_len, max_line_len, MAX_SEGMENT_LEN),
            &mut whole,
        );
        compared += whole.matches.len();
        for &segment_len in lengths {
            let config = config(chunk_len, max_line_len, segment_len);
            let mut parts = Run::default();
            let outcome = search(path, query, &config, &mut parts);
            let what = format!("{name}, query {number}, segments of {segment_len}");
            assert_eq!(outcome, expected, "{what}");
            assert_eq!(parts.matches, whole.matches, "{what}");
            assert_progress_grows(&parts.progress, total);
            for stop_after in [1, 2, whole.matches.len() / 2, whole.matches.len()] {
                if stop_after == 0 {
                    continue;
                }
                let mut one = Run {
                    stop_after: Some(stop_after),
                    ..Run::default()
                };
                let mut many = Run {
                    stop_after: Some(stop_after),
                    ..Run::default()
                };
                let expected = search(
                    path,
                    query,
                    &self::config(chunk_len, max_line_len, MAX_SEGMENT_LEN),
                    &mut one,
                );
                let outcome = search(path, query, &config, &mut many);
                assert_eq!(outcome, expected, "{what}, stopped after {stop_after}");
                assert_eq!(
                    many.matches, one.matches,
                    "{what}, stopped after {stop_after}"
                );
            }
        }
    }
    assert!(compared > 0, "{name}: nothing was compared");
}

/// Boundaries everywhere: inside CRLF pairs and multibyte characters, in a
/// line longer than the maximum, at the end.
fn crafted() -> Vec<u8> {
    let mut bytes = Vec::new();
    for index in 0..12 {
        bytes.extend_from_slice("2026 INFO Zürich 東京 x 123".as_bytes());
        if index % 4 == 3 {
            bytes.extend_from_slice(&[b'o'; 90]);
            bytes.extend_from_slice(b" INFO after the cut");
        }
        if index == 5 {
            bytes.extend_from_slice(b" ERROR");
        }
        bytes.extend_from_slice(if index % 2 == 0 { b"\r\n" } else { b"\n" });
    }
    bytes.extend_from_slice("\nlast INFO 東京".as_bytes());
    bytes
}

fn utf16(text: &[u8], little_endian: bool) -> Vec<u8> {
    let text = String::from_utf8_lossy(text);
    let mut bytes: Vec<u8> = if little_endian {
        vec![0xFF, 0xFE]
    } else {
        vec![0xFE, 0xFF]
    };
    for unit in text.encode_utf16() {
        bytes.extend(if little_endian {
            unit.to_le_bytes()
        } else {
            unit.to_be_bytes()
        });
    }
    bytes
}

#[test]
fn crafted_sources_give_the_same_results_in_any_segments() {
    let dir = TempDir::new("segments-crafted");
    let mut with_bom = vec![0xEF, 0xBB, 0xBF];
    with_bom.extend_from_slice(&crafted());
    let len = crafted().len();
    for (name, bytes) in [
        ("utf8", crafted()),
        ("utf8 bom", with_bom),
        ("utf16 le", utf16(&crafted(), true)),
        ("utf16 be", utf16(&crafted(), false)),
    ] {
        let path = dir.file(&format!("{}.log", name.replace(' ', "-")), &bytes);
        let lengths = [1, 2, 3, 7, 300, 4 * len];
        assert_segments_agree(name, &path, 5, 64, &lengths);
        assert_segments_agree(
            &format!("{name}, short lines"),
            &path,
            64 * 1024,
            40,
            &lengths,
        );
    }
}

#[test]
fn generated_logs_give_the_same_results_in_any_segments() {
    let encodings = [
        Encoding::Utf8,
        Encoding::Utf8Bom,
        Encoding::Utf16Le,
        Encoding::Utf16Be,
    ];
    for seed in 0..4_u64 {
        let dir = TempDir::new("segments-generated");
        let path = dir.path_of("generated.log");
        let generator = GeneratorConfig {
            target_bytes: 24 * 1024,
            seed,
            encoding: encodings[seed as usize],
            line_ending: LineEnding::Mixed,
            long_line_per_mille: 20,
            long_line_bytes: 3_000,
            partial_final_record: true,
            ..GeneratorConfig::default()
        };
        must(write_file(&generator, &path), "generate");
        assert_segments_agree(
            &format!("seed {seed}"),
            &path,
            4096,
            2048,
            &[1, 3, 500, 4096, 1 << 20],
        );
    }
}

#[test]
fn a_segment_with_more_matches_than_a_worker_keeps_gives_the_same_results() {
    let dir = TempDir::new("segments-dense");
    // 300,000 one-letter matches: segments of 1 MiB hold more than a worker
    // keeps, segments of 64 KiB fewer.
    let path = dir.file("dense.log", &b"aaaaa\n".repeat(60_000));
    let query = Query::from(literal("a", CaseSensitivity::Sensitive));
    let mut small = Run::default();
    let mut large = Run::default();
    let expected = search(
        &path,
        &query,
        &config(64 * 1024, 1024, 64 * 1024),
        &mut small,
    );
    let outcome = search(&path, &query, &config(64 * 1024, 1024, 1 << 20), &mut large);
    assert_eq!(outcome, expected);
    assert_eq!(small.matches.len(), 300_000);
    assert_eq!(large.matches, small.matches);
    assert_progress_grows(&large.progress, 360_000);
    for stop_after in [1, 70_000, 299_999] {
        let mut one = Run {
            stop_after: Some(stop_after),
            ..Run::default()
        };
        let mut many = Run {
            stop_after: Some(stop_after),
            ..Run::default()
        };
        let expected = search(&path, &query, &config(64 * 1024, 1024, 64 * 1024), &mut one);
        let outcome = search(&path, &query, &config(64 * 1024, 1024, 1 << 20), &mut many);
        assert_eq!(outcome, expected, "stopped after {stop_after}");
        assert_eq!(many.matches, one.matches);
    }
}

/// A generated log of about `bytes`, for the tests that need many segments.
fn big_log(dir: &TempDir, name: &str, bytes: u64, seed: u64) -> std::path::PathBuf {
    let path = dir.path_of(name);
    let generator = GeneratorConfig {
        target_bytes: bytes,
        seed,
        ..GeneratorConfig::default()
    };
    must(write_file(&generator, &path), "generate");
    path
}

#[test]
fn cancelling_from_another_thread_hands_over_a_prefix_and_returns_promptly() {
    let dir = TempDir::new("segments-cancel");
    let path = big_log(&dir, "app.log", 24 << 20, 3);
    let query = Query::from(literal("INFO", CaseSensitivity::Sensitive));
    let small = config(64 * 1024, 1 << 20, 64 * 1024);
    let mut all = Run::default();
    let complete = search(&path, &query, &small, &mut all);
    let SearchOutcome::Complete(totals) = complete else {
        panic!("not complete: {complete:?}");
    };
    let reader = reader(&path);
    let encoding = must(
        detect_source_encoding(&reader, EncodingChoice::Detect),
        "detect",
    );
    for round in 0..20_u64 {
        let token = CancellationToken::new();
        let canceller = {
            let token = token.clone();
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_millis(1 + round % 7));
                token.cancel();
                Instant::now()
            })
        };
        let mut run = Run::default();
        let outcome = must(
            search_source(&reader, encoding, &query, &small, &token, &mut run),
            "search",
        );
        let returned = Instant::now();
        let cancelled_at = must(canceller.join().map_err(|_| "canceller panicked"), "join");
        let summary = match outcome {
            SearchOutcome::Cancelled(summary) => summary,
            SearchOutcome::Complete(summary) => {
                assert_eq!(summary, totals, "round {round}");
                continue;
            }
            SearchOutcome::Stopped(_) => panic!("round {round}: stopped"),
        };
        assert_eq!(
            run.matches[..],
            all.matches[..run.matches.len()],
            "round {round}: a prefix"
        );
        assert_eq!(summary.matches, run.matches.len() as u64, "round {round}");
        assert!(summary.lines < totals.lines, "round {round}");
        if let Some(last) = run.matches.last() {
            assert!(summary.lines >= last.line_number, "round {round}");
        }
        let latency = returned.saturating_duration_since(cancelled_at);
        assert!(
            latency < Duration::from_secs(2),
            "round {round}: took {latency:?}"
        );
    }
}

#[test]
fn cancelling_from_a_match_ends_after_that_line_in_any_segments() {
    let dir = TempDir::new("segments-cancel-match");
    let path = big_log(&dir, "app.log", 4 << 20, 5);
    let query = Query::from(literal("o", CaseSensitivity::Sensitive));
    let reader = reader(&path);
    let encoding = must(
        detect_source_encoding(&reader, EncodingChoice::Detect),
        "detect",
    );
    let mut outcomes = Vec::new();
    for segment_len in [MAX_SEGMENT_LEN, 64 * 1024, 4096, 300] {
        for round in 0..20 {
            let token = CancellationToken::new();
            let mut seen = Vec::new();
            let outcome = must(
                search_source(
                    &reader,
                    encoding,
                    &query,
                    &config(64 * 1024, 1 << 20, segment_len),
                    &token,
                    &mut |found: SearchMatch| {
                        seen.push(found);
                        if seen.len() == 1_000 {
                            token.cancel();
                        }
                        ControlFlow::Continue(())
                    },
                ),
                "search",
            );
            let SearchOutcome::Cancelled(summary) = outcome else {
                panic!("segments of {segment_len}, round {round}: {outcome:?}");
            };
            let line = seen[999].line_number;
            assert!(seen.iter().all(|found| found.line_number <= line));
            assert_eq!(summary.lines, line);
            assert_eq!(summary.matches, seen.len() as u64);
            outcomes.push((summary, seen.len()));
        }
    }
    assert!(
        outcomes.windows(2).all(|pair| pair[0] == pair[1]),
        "the same in any segments"
    );
}

#[test]
fn a_source_that_shrinks_during_a_parallel_search_is_reported() {
    for _round in 0..20 {
        let dir = TempDir::new("segments-shrink");
        // Far more segments than are searched at once, so that some start
        // after the source shrank.
        let path = big_log(&dir, "app.log", 8 << 20, 9);
        let reader = reader(&path);
        let encoding = must(
            detect_source_encoding(&reader, EncodingChoice::Detect),
            "detect",
        );
        let query = Query::from(literal("INFO", CaseSensitivity::Sensitive));
        let mut truncated = false;
        let result = search_source(
            &reader,
            encoding,
            &query,
            &config(64 * 1024, 1 << 20, 16 * 1024),
            &CancellationToken::new(),
            &mut |_: SearchMatch| {
                if !std::mem::replace(&mut truncated, true) {
                    must(
                        OpenOptions::new().write(true).truncate(true).open(&path),
                        "truncate",
                    );
                }
                ControlFlow::Continue(())
            },
        );
        assert!(
            matches!(
                result,
                Err(SearchError::Index(IndexError::SourceChanged { .. }))
            ),
            "got {result:?}"
        );
    }
}

/// Keeps the matches of one source of [`search_sources`].
struct Collect(Vec<SearchMatch>);

impl SearchSink for Collect {
    fn on_match(&mut self, found: SearchMatch) -> ControlFlow<()> {
        self.0.push(found);
        ControlFlow::Continue(())
    }
}

#[test]
fn many_sources_in_parallel_segments_share_the_pool_without_blocking() {
    let dir = TempDir::new("segments-sources");
    let count = 4 * rayon::current_num_threads() as u64 + 3;
    let sources: Vec<SearchSource> = (0..count)
        .map(|index| SearchSource {
            id: SourceId::from_raw(index + 1),
            path: big_log(
                &dir,
                &format!("app-{index}.log"),
                (256 << 10) * (1 + index % 3),
                index,
            ),
        })
        .collect();
    let query = Query::from(literal("INFO", CaseSensitivity::Sensitive));
    let small = config(64 * 1024, 1 << 20, 16 * 1024);
    for _round in 0..20 {
        let reports = std::sync::Mutex::new(Vec::new());
        search_sources(
            &sources,
            &query,
            &small,
            &CancellationToken::new(),
            |_| Collect(Vec::new()),
            |report: SourceReport, sink: Collect| {
                reports
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .push((report.id, format!("{:?}", report.result), sink.0));
            },
        );
        let mut reports = reports
            .into_inner()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        reports.sort_by_key(|(id, _, _)| *id);
        assert_eq!(reports.len() as u64, count);
        for (source, (id, result, found)) in sources.iter().zip(reports) {
            assert_eq!(id, source.id);
            let mut alone = Run::default();
            let expected = search(
                &source.path,
                &query,
                &config(64 * 1024, 1 << 20, MAX_SEGMENT_LEN),
                &mut alone,
            );
            assert_eq!(result, format!("{:?}", Ok::<_, SearchError>(expected)));
            assert_eq!(found, alone.matches);
        }
    }
}

#[test]
fn segment_lengths_are_validated() {
    let base = SearchConfig::default();
    assert_eq!(base.segment_len(), logsy_search::DEFAULT_SEGMENT_LEN);
    for wrong in [0, MAX_SEGMENT_LEN + 1] {
        let result = base.with_segment_len(wrong);
        assert!(
            matches!(result, Err(SearchError::InvalidConfig { .. })),
            "{wrong}: {result:?}"
        );
    }
    assert_eq!(must(base.with_segment_len(1), "one byte").segment_len(), 1);
}
