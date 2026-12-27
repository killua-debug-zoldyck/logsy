//! Context lines around a match, jumping to the original source and search
//! within results.

use std::fs::OpenOptions;
use std::ops::ControlFlow;

use log_gen::{Encoding, LineEnding};
use logsy_index::{CheckpointInterval, LineIndex, LineLookup, LineScanner, build_index};
use logsy_io::{EncodingChoice, detect_source_encoding};
use logsy_model::{ByteOffset, ByteSpan, CancellationToken, SourceId};
use logsy_search::{
    CaseSensitivity, ContextRequest, LiteralPattern, MAX_CONTEXT_LINES, Matcher, Query, ResultCap,
    SearchConfig, SearchError, SearchMatch, SearchOutcome, SearchResults, SourceMatch,
    match_context, refine_lines,
};

use crate::support::{TempDir, must, reader, search_file};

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

fn context(before: u32, after: u32) -> ContextRequest {
    must(ContextRequest::new(before, after), "context request")
}

fn span(start: u64, end: u64) -> ByteSpan {
    must(
        ByteSpan::new(ByteOffset::new(start), ByteOffset::new(end)),
        "span",
    )
}

/// Twenty lines "line 01" to "line 20", each followed by CRLF.
fn twenty_lines() -> Vec<u8> {
    (1..=20)
        .map(|number| format!("line {number:02}\r\n"))
        .collect::<String>()
        .into_bytes()
}

/// The single match of `text` in the file at `path`.
fn only_match(path: &std::path::Path, text: &str) -> SearchMatch {
    let (found, _) = search_file(path, &literal(text), SearchConfig::default());
    assert_eq!(found.len(), 1, "{text:?}");
    found[0]
}

fn texts_and_numbers(context: &logsy_search::MatchContext) -> Vec<(u64, String)> {
    context
        .lines
        .iter()
        .map(|line| (line.number, line.text.clone()))
        .collect()
}

#[test]
fn context_lines_surround_the_match_line() {
    let dir = TempDir::new("context");
    let path = dir.file("f.log", &twenty_lines());
    let found = only_match(&path, "line 10");
    let reader = reader(&path);
    let encoding = must(
        detect_source_encoding(&reader, EncodingChoice::Detect),
        "detect",
    );

    let result = must(
        match_context(
            &reader,
            encoding,
            &found,
            context(3, 2),
            &SearchConfig::default(),
        ),
        "context",
    );

    assert_eq!(
        texts_and_numbers(&result),
        (7..=12)
            .map(|number| (number, format!("line {number:02}")))
            .collect::<Vec<_>>()
    );
    assert_eq!(result.match_index, 3);
    assert_eq!(result.lines[3].span, found.line);
    assert_eq!(result.lines[0].span, span(54, 61), "line 7 without CRLF");
    assert!(!result.before_cut_short);
}

#[test]
fn context_stops_at_the_edges_of_the_source() {
    let dir = TempDir::new("context-edges");
    let path = dir.file("f.log", &twenty_lines());
    let reader = reader(&path);
    let encoding = must(
        detect_source_encoding(&reader, EncodingChoice::Detect),
        "detect",
    );

    let first = only_match(&path, "line 02");
    let result = must(
        match_context(
            &reader,
            encoding,
            &first,
            context(5, 1),
            &SearchConfig::default(),
        ),
        "context",
    );
    assert_eq!(
        texts_and_numbers(&result),
        vec![
            (1, "line 01".to_owned()),
            (2, "line 02".to_owned()),
            (3, "line 03".to_owned())
        ]
    );
    assert_eq!(result.match_index, 1);
    assert!(!result.before_cut_short, "the source start is not a cut");

    let last = only_match(&path, "line 20");
    let result = must(
        match_context(
            &reader,
            encoding,
            &last,
            context(0, 4),
            &SearchConfig::default(),
        ),
        "context",
    );
    assert_eq!(texts_and_numbers(&result), vec![(20, "line 20".to_owned())]);
}

#[test]
fn context_lines_of_utf16_sources_are_decoded() {
    let dir = TempDir::new("context-utf16");
    let mut bytes = vec![0xFE, 0xFF];
    bytes.extend(
        "first\r\nsecond ERROR\r\nthird\n"
            .encode_utf16()
            .flat_map(u16::to_be_bytes),
    );
    let path = dir.file("f.log", &bytes);
    let found = only_match(&path, "ERROR");
    let reader = reader(&path);
    let encoding = must(
        detect_source_encoding(&reader, EncodingChoice::Detect),
        "detect",
    );

    let result = must(
        match_context(
            &reader,
            encoding,
            &found,
            context(1, 1),
            &SearchConfig::default(),
        ),
        "context",
    );

    assert_eq!(
        texts_and_numbers(&result),
        vec![
            (1, "first".to_owned()),
            (2, "second ERROR".to_owned()),
            (3, "third".to_owned())
        ]
    );
}

#[test]
fn an_overlong_neighbour_is_cut_and_flagged() {
    let dir = TempDir::new("context-long");
    let mut contents = vec![b'x'; 5000];
    contents.extend(b"\nhit\n");
    contents.extend(vec![b'y'; 5000]);
    contents.extend(b"\n");
    let path = dir.file("f.log", &contents);
    let found = only_match(&path, "hit");
    let reader = reader(&path);
    let encoding = must(
        detect_source_encoding(&reader, EncodingChoice::Detect),
        "detect",
    );
    let config = must(SearchConfig::new(256, 1000), "config");

    let result = must(
        match_context(&reader, encoding, &found, context(1, 1), &config),
        "context",
    );

    assert!(
        result.before_cut_short,
        "the previous line starts beyond the scan limit"
    );
    assert_eq!(texts_and_numbers(&result)[0], (2, "hit".to_owned()));
    assert_eq!(result.match_index, 0);
    let after = &result.lines[1];
    assert_eq!(after.number, 3);
    assert_eq!(after.span, span(5005, 10_005));
    assert!(after.truncated);
    assert_eq!(after.text, "y".repeat(1000));
}

#[test]
fn context_requests_are_validated() {
    assert!(ContextRequest::new(MAX_CONTEXT_LINES, MAX_CONTEXT_LINES).is_ok());
    for (before, after) in [(MAX_CONTEXT_LINES + 1, 0), (0, MAX_CONTEXT_LINES + 1)] {
        assert!(matches!(
            ContextRequest::new(before, after),
            Err(SearchError::InvalidConfig { .. })
        ));
    }
}

#[test]
fn every_match_jumps_to_the_same_line_by_number_and_by_offset() {
    for encoding in [Encoding::Utf8, Encoding::Utf16Le, Encoding::Utf16Be] {
        let dir = TempDir::new("jump");
        let (path, _) = dir.generated(encoding, LineEnding::Mixed, 64 * 1024);
        let (found, _) = search_file(&path, &literal("WARN"), SearchConfig::default());
        assert!(!found.is_empty());
        let reader = reader(&path);
        let resolved = must(
            detect_source_encoding(&reader, EncodingChoice::Detect),
            "detect",
        );
        let mut index = LineIndex::new(must(CheckpointInterval::new(16), "interval"), resolved);
        must(
            build_index(&reader, &mut index, 4096, |_| ControlFlow::Continue(())),
            "index",
        );
        let lookup = LineLookup::new(&index, &reader);
        let mut scanner = must(LineScanner::new(4096), "scanner");

        for found in found {
            let by_number = must(lookup.line_span(&mut scanner, found.line_number), "span");
            assert_eq!(by_number, Some(found.line), "{encoding:?}");
            let by_offset = must(
                lookup.line_number_at(&mut scanner, found.matched.start()),
                "number",
            );
            assert_eq!(by_offset, Some(found.line_number), "{encoding:?}");
        }
    }
}

/// Collects the matches of refining `previous` with `query`.
fn refine(
    path: &std::path::Path,
    previous: &[SearchMatch],
    query: &Query,
    config: &SearchConfig,
    token: &CancellationToken,
) -> Result<(Vec<SearchMatch>, SearchOutcome), SearchError> {
    let reader = reader(path);
    let encoding = must(
        detect_source_encoding(&reader, EncodingChoice::Detect),
        "detect",
    );
    let mut results = SearchResults::new(ResultCap::default());
    for found in previous {
        results.insert(SourceMatch {
            source: SourceId::from_raw(1),
            found: *found,
        });
    }
    let mut refined = Vec::new();
    let outcome = refine_lines(
        &reader,
        encoding,
        results.lines_of(SourceId::from_raw(1)),
        query,
        config,
        token,
        &mut |found| {
            refined.push(found);
            ControlFlow::Continue(())
        },
    )?;
    Ok((refined, outcome))
}

#[test]
fn searching_within_results_matches_only_on_result_lines() {
    for encoding in [Encoding::Utf8, Encoding::Utf16Le] {
        let dir = TempDir::new("refine");
        let (path, _) = dir.generated(encoding, LineEnding::CrLf, 64 * 1024);
        let config = SearchConfig::default();
        let (errors, _) = search_file(&path, &literal("ERROR"), config);
        let (workers, _) = search_file(&path, &literal("worker-"), config);
        let error_lines: Vec<u64> = errors.iter().map(|found| found.line_number).collect();
        let expected: Vec<_> = workers
            .into_iter()
            .filter(|found| error_lines.contains(&found.line_number))
            .collect();
        assert!(!expected.is_empty());

        let (refined, outcome) = must(
            refine(
                &path,
                &errors,
                &Query::from(literal("worker-")),
                &config,
                &CancellationToken::new(),
            ),
            "refine",
        );

        assert_eq!(refined, expected, "{encoding:?}");
        let SearchOutcome::Complete(summary) = outcome else {
            panic!("{outcome:?}");
        };
        let mut distinct = error_lines.clone();
        distinct.dedup();
        assert_eq!(
            summary.lines,
            distinct.len() as u64,
            "each result line once"
        );
    }
}

#[test]
fn refinement_honours_exclusions_and_cancellation() {
    let dir = TempDir::new("refine-exclude");
    let path = dir.file("f.log", b"a x\nb x\na y\nc\n");
    let config = SearchConfig::default();
    let (previous, _) = search_file(&path, &literal("a"), config);
    let query = must(Query::new(vec![literal("a")], vec![literal("y")]), "query");

    let (refined, _) = must(
        refine(&path, &previous, &query, &config, &CancellationToken::new()),
        "refine",
    );
    assert_eq!(
        refined
            .iter()
            .map(|found| found.line_number)
            .collect::<Vec<_>>(),
        vec![1]
    );

    let cancelled = CancellationToken::new();
    cancelled.cancel();
    let (refined, outcome) = must(
        refine(&path, &previous, &query, &config, &cancelled),
        "refine",
    );
    assert!(refined.is_empty());
    assert!(matches!(outcome, SearchOutcome::Cancelled(_)));
}

#[test]
fn refining_results_of_a_source_that_shrank_is_reported() {
    let dir = TempDir::new("refine-shrunk");
    let path = dir.file("f.log", &b"hit line\n".repeat(100));
    let config = SearchConfig::default();
    let (previous, _) = search_file(&path, &literal("hit"), config);
    must(
        OpenOptions::new().write(true).truncate(true).open(&path),
        "truncate",
    );

    let result = refine(
        &path,
        &previous,
        &Query::from(literal("line")),
        &config,
        &CancellationToken::new(),
    );

    assert!(
        matches!(result, Err(SearchError::Index(_))),
        "got {result:?}"
    );
}
