//! Cancelling a search: before it starts, from a match, and while skipping a
//! giant line.

use std::fs::OpenOptions;
use std::ops::ControlFlow;
use std::path::Path;
use std::process::Command;
use std::time::{Duration, Instant};

use logsy_io::{EncodingChoice, detect_source_encoding};
use logsy_model::CancellationToken;
use logsy_search::{
    CaseSensitivity, LiteralPattern, Matcher, SearchConfig, SearchOutcome, search_source,
};

use crate::support::{TempDir, must, reader};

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

/// Runs a search with `token`, calling `on_match` for each match.
fn run(
    path: &Path,
    matcher: &Matcher,
    config: SearchConfig,
    token: &CancellationToken,
    mut on_match: impl FnMut(logsy_search::SearchMatch) -> ControlFlow<()>,
) -> SearchOutcome {
    let reader = reader(path);
    let encoding = must(
        detect_source_encoding(&reader, EncodingChoice::Detect),
        "detect",
    );
    must(
        search_source(
            &reader,
            encoding,
            &logsy_search::Query::from(matcher.clone()),
            &config,
            token,
            &mut on_match,
        ),
        "search",
    )
}

#[test]
fn a_search_cancelled_before_it_starts_reads_nothing() {
    let dir = TempDir::new("cancel-before");
    let path = dir.file("f.log", &b"hit\n".repeat(1000));
    let token = CancellationToken::new();
    token.cancel();
    let mut reported = 0;

    let outcome = run(
        &path,
        &literal("hit"),
        SearchConfig::default(),
        &token,
        |_| {
            reported += 1;
            ControlFlow::Continue(())
        },
    );

    let SearchOutcome::Cancelled(summary) = outcome else {
        panic!("not cancelled: {outcome:?}");
    };
    assert_eq!(reported, 0);
    assert_eq!((summary.lines, summary.matches), (0, 0));
}

#[test]
fn a_search_stops_within_the_line_where_it_was_cancelled() {
    let dir = TempDir::new("cancel-match");
    let path = dir.file("f.log", &b"hit hit hit\n".repeat(10_000));
    let token = CancellationToken::new();
    let mut lines_reported = Vec::new();

    let outcome = run(
        &path,
        &literal("hit"),
        SearchConfig::default(),
        &token,
        |found| {
            lines_reported.push(found.line_number);
            token.cancel();
            ControlFlow::Continue(())
        },
    );

    let SearchOutcome::Cancelled(summary) = outcome else {
        panic!("not cancelled: {outcome:?}");
    };
    assert_eq!(
        lines_reported,
        vec![1, 1, 1],
        "only the rest of the current line is matched after cancelling"
    );
    assert_eq!(summary.lines, 1);
    assert_eq!(summary.matches, 3);
}

/// Marks `path` sparse, so extending it allocates no clusters.
fn make_sparse(path: &Path) {
    let status = must(
        Command::new("fsutil")
            .args(["sparse", "setflag"])
            .arg(path)
            .status(),
        "run fsutil",
    );
    assert!(status.success(), "fsutil sparse setflag failed: {status}");
}

#[test]
fn cancelling_while_skipping_a_giant_line_is_responsive() {
    // 64 GiB of zero bytes without a line break: skipping it entirely would
    // take many seconds, so a prompt return shows the skip checks the token.
    const LEN: u64 = 64 << 30;
    let dir = TempDir::new("cancel-giant");
    let path = dir.file("giant.log", b"");
    make_sparse(&path);
    let file = must(OpenOptions::new().write(true).open(&path), "open");
    must(file.set_len(LEN), "extend sparse file");
    drop(file);

    let token = CancellationToken::new();
    let canceller = {
        let token = token.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(100));
            token.cancel();
            Instant::now()
        })
    };
    let config = must(SearchConfig::new(64 * 1024, 64 * 1024), "config");

    let outcome = run(&path, &literal("needle"), config, &token, |_| {
        ControlFlow::Continue(())
    });
    let returned = Instant::now();
    let cancelled_at = canceller.join().unwrap();

    assert!(
        matches!(outcome, SearchOutcome::Cancelled(_)),
        "got {outcome:?}"
    );
    // Latency is one read chunk; the bound only allows for a loaded runner.
    let latency = returned.saturating_duration_since(cancelled_at);
    assert!(latency < Duration::from_secs(2), "took {latency:?}");
}
