//! Searching a source: byte-accurate matches in every encoding, line numbers,
//! read-chunk boundaries, overlong lines and stopping.

use std::ops::ControlFlow;

use log_gen::{Encoding, LineEnding};
use logsy_io::{EncodingChoice, decode, detect_source_encoding};
use logsy_model::{ByteOffset, ByteSpan};
use logsy_search::{
    CaseSensitivity, DEFAULT_MAX_LINE_LEN, DEFAULT_SEARCH_CHUNK_LEN, LiteralPattern, Matcher,
    SearchConfig, SearchError, SearchMatch, SearchOutcome, search_source,
};

use crate::support::{TempDir, matches_in, must, reader, search_file};

fn sensitive(text: &str) -> Matcher {
    must(
        Matcher::literal(&LiteralPattern {
            text: text.to_owned(),
            case: CaseSensitivity::Sensitive,
            whole_word: false,
        }),
        "compile",
    )
}

fn config(chunk_len: usize, max_line_len: usize) -> SearchConfig {
    must(SearchConfig::new(chunk_len, max_line_len), "config")
}

fn span(start: u64, end: u64) -> ByteSpan {
    must(
        ByteSpan::new(ByteOffset::new(start), ByteOffset::new(end)),
        "span",
    )
}

/// Reference: decode the whole content, split it on LF (dropping a CR before
/// it) and find the pattern in each line with `str::match_indices`; map each
/// match back through the whole-content offset map.
fn reference(bytes: &[u8], encoding: Encoding, needle: &str) -> Vec<SearchMatch> {
    let (source_encoding, start) = match encoding {
        Encoding::Utf8 => (logsy_io::SourceEncoding::Utf8, 0),
        Encoding::Utf8Bom => (logsy_io::SourceEncoding::Utf8, 3),
        Encoding::Utf16Le => (logsy_io::SourceEncoding::Utf16Le, 2),
        Encoding::Utf16Be => (logsy_io::SourceEncoding::Utf16Be, 2),
    };
    let whole = decode(
        source_encoding,
        &bytes[start..],
        ByteOffset::new(start as u64),
    );
    let text = whole.text();
    let map = whole.map();
    let mut expected = Vec::new();
    let mut line_start = 0_usize;
    let mut number = 0_u64;
    let mut lines: Vec<(usize, usize)> = Vec::new();
    for (position, _) in text.match_indices('\n') {
        let end = if text[line_start..position].ends_with('\r') {
            position - 1
        } else {
            position
        };
        lines.push((line_start, end));
        line_start = position + 1;
    }
    if line_start < text.len() {
        lines.push((line_start, text.len()));
    }
    for (line_from, line_to) in lines {
        number += 1;
        let line = must(
            map.source_span(line_from..line_to).ok_or("line span"),
            "map line",
        );
        for (position, found) in text[line_from..line_to].match_indices(needle) {
            let from = line_from + position;
            let matched = must(
                map.source_span(from..from + found.len())
                    .ok_or("match span"),
                "map match",
            );
            expected.push(SearchMatch {
                line_number: number,
                line,
                matched,
                pattern: 0,
            });
        }
    }
    expected
}

#[test]
fn matches_equal_an_independent_reference_in_every_encoding() {
    for encoding in [
        Encoding::Utf8,
        Encoding::Utf8Bom,
        Encoding::Utf16Le,
        Encoding::Utf16Be,
    ] {
        let dir = TempDir::new("reference");
        let (path, bytes) = dir.generated(encoding, LineEnding::Mixed, 96 * 1024);
        let expected = reference(&bytes, encoding, "ERROR");
        assert!(expected.len() > 5, "the fixture has errors to find");

        let (found, outcome) = search_file(&path, &sensitive("ERROR"), SearchConfig::default());

        assert_eq!(found, expected, "{encoding:?}");
        let SearchOutcome::Complete(summary) = outcome else {
            panic!("search stopped: {outcome:?}");
        };
        assert_eq!(summary.matches, expected.len() as u64);
        assert_eq!(summary.searched_bytes, bytes.len() as u64);
        assert_eq!(summary.truncated_lines, 0);
    }
}

#[test]
fn matched_bytes_decode_to_the_matched_text() {
    for encoding in [Encoding::Utf16Le, Encoding::Utf16Be, Encoding::Utf8] {
        let dir = TempDir::new("bytes");
        let (path, bytes) = dir.generated(encoding, LineEnding::CrLf, 32 * 1024);
        let resolved = must(
            detect_source_encoding(&reader(&path), EncodingChoice::Detect),
            "detect",
        );

        let (found, _) = search_file(&path, &sensitive("Request"), SearchConfig::default());

        assert!(!found.is_empty());
        for found_match in found {
            let range = found_match.matched.start().get() as usize
                ..found_match.matched.end().get() as usize;
            let text = decode(
                resolved.encoding,
                &bytes[range],
                found_match.matched.start(),
            );
            assert_eq!(text.text(), "Request", "{encoding:?}");
            assert!(found_match.line.start() <= found_match.matched.start());
            assert!(found_match.matched.end() <= found_match.line.end());
        }
    }
}

#[test]
fn a_small_file_reports_lines_and_byte_spans() {
    let dir = TempDir::new("small");
    let path = dir.file("f.log", b"no match\r\nan ERROR here ERROR\nlast ERROR");

    let (found, outcome) = search_file(&path, &sensitive("ERROR"), SearchConfig::default());

    assert_eq!(
        found,
        vec![
            SearchMatch {
                line_number: 2,
                line: span(10, 29),
                matched: span(13, 18),
                pattern: 0,
            },
            SearchMatch {
                line_number: 2,
                line: span(10, 29),
                matched: span(24, 29),
                pattern: 0,
            },
            SearchMatch {
                line_number: 3,
                line: span(30, 40),
                matched: span(35, 40),
                pattern: 0,
            },
        ]
    );
    let SearchOutcome::Complete(summary) = outcome else {
        panic!("stopped");
    };
    assert_eq!(summary.lines, 3);
    assert_eq!(summary.matches, 3);
}

#[test]
fn read_chunk_boundaries_do_not_change_the_matches() {
    let dir = TempDir::new("chunks");
    let (path, _) = dir.generated(Encoding::Utf16Le, LineEnding::Mixed, 24 * 1024);
    let matcher = sensitive("CorrelationId=");
    let (whole, _) = search_file(&path, &matcher, SearchConfig::default());
    assert!(!whole.is_empty());

    for chunk_len in [1, 2, 3, 7, 64] {
        let (found, _) = search_file(&path, &matcher, config(chunk_len, 64 * 1024));
        assert_eq!(found, whole, "chunk length {chunk_len}");
    }
}

#[test]
fn an_overlong_line_is_searched_in_its_first_bytes_and_counted() {
    let dir = TempDir::new("overlong");
    let mut contents = b"key ".to_vec();
    contents.extend(std::iter::repeat_n(b'x', 100));
    contents.extend(b" key\nkey\n");
    let path = dir.file("f.log", &contents);

    let (found, outcome) = search_file(&path, &sensitive("key"), config(16, 32));

    assert_eq!(
        found,
        vec![
            SearchMatch {
                line_number: 1,
                line: span(0, 108),
                matched: span(0, 3),
                pattern: 0,
            },
            SearchMatch {
                line_number: 2,
                line: span(109, 112),
                matched: span(109, 112),
                pattern: 0,
            },
        ],
        "the match after the first 32 bytes of line 1 is not searched"
    );
    let SearchOutcome::Complete(summary) = outcome else {
        panic!("stopped");
    };
    assert_eq!(summary.truncated_lines, 1, "never cut silently");
}

#[test]
fn the_caller_can_stop_a_search() {
    let dir = TempDir::new("stop");
    let path = dir.file("f.log", &b"hit\n".repeat(100));
    let reader = reader(&path);
    let encoding = must(
        detect_source_encoding(&reader, EncodingChoice::Detect),
        "detect",
    );
    let mut seen = 0;

    let outcome = must(
        search_source(
            &reader,
            encoding,
            &logsy_search::Query::from(sensitive("hit")),
            &SearchConfig::default(),
            &logsy_model::CancellationToken::new(),
            &mut |_| {
                seen += 1;
                if seen == 3 {
                    ControlFlow::Break(())
                } else {
                    ControlFlow::Continue(())
                }
            },
        ),
        "search",
    );

    assert_eq!(seen, 3);
    let SearchOutcome::Stopped(summary) = outcome else {
        panic!("not stopped: {outcome:?}");
    };
    assert_eq!(summary.matches, 3);
    assert_eq!(summary.lines, 3);
}

#[test]
fn the_matcher_and_the_search_agree_on_a_line() {
    let matcher = sensitive("ab");
    let dir = TempDir::new("agree");
    let path = dir.file("f.log", b"abcab");
    let (found, _) = search_file(&path, &matcher, SearchConfig::default());
    let ranges: Vec<_> = found
        .iter()
        .map(|found_match| {
            found_match.matched.start().get() as usize..found_match.matched.end().get() as usize
        })
        .collect();
    assert_eq!(ranges, matches_in(&matcher, "abcab"));
}

#[test]
fn search_configuration_is_validated() {
    assert_eq!(
        SearchConfig::default(),
        config(DEFAULT_SEARCH_CHUNK_LEN, DEFAULT_MAX_LINE_LEN)
    );
    for (chunk_len, max_line_len) in [
        (0, 1024),
        (1024, 0),
        (logsy_search::MAX_SEARCH_CHUNK_LEN + 1, 1024),
        (1024, logsy_search::MAX_LINE_LEN_CEILING + 1),
    ] {
        let result = SearchConfig::new(chunk_len, max_line_len);
        assert!(
            matches!(result, Err(SearchError::InvalidConfig { .. })),
            "{chunk_len}, {max_line_len}: {result:?}"
        );
    }
}
