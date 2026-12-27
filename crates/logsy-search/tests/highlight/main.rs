//! Highlighting one line by ordered rules.

use std::fmt::Display;
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};

use logsy_io::{
    EncodingChoice, PositionedReader, ReadLimits, TextPrefix, detect_source_encoding,
    read_text_prefix,
};
use logsy_model::{ByteOffset, ByteSpan};
use logsy_search::{
    CaseSensitivity, DEFAULT_MAX_HIGHLIGHT_LEN, HighlightLimit, Highlighter, LineHighlights,
    LiteralPattern, MAX_HIGHLIGHT_LEN_CEILING, MAX_HIGHLIGHT_RULES, Matcher, RegexLimits,
    RegexPattern,
};

fn must<T, E: Display>(result: Result<T, E>) -> T {
    result.unwrap_or_else(|error| panic!("{error}"))
}

fn literal(text: &str) -> Matcher {
    must(Matcher::literal(&LiteralPattern {
        text: text.to_owned(),
        ..LiteralPattern::default()
    }))
}

fn regex(pattern: &str) -> Matcher {
    let pattern = RegexPattern {
        pattern: pattern.to_owned(),
        case: CaseSensitivity::Sensitive,
    };
    must(Matcher::regex(&pattern, &RegexLimits::default()))
}

/// `bytes` as one line of a file, read up to `max_bytes`.
fn line(bytes: &[u8], max_bytes: usize) -> TextPrefix {
    static COUNTER: AtomicU32 = AtomicU32::new(0);
    let path: PathBuf = std::env::temp_dir().join(format!(
        "logsy-search-highlight-{}-{}.log",
        std::process::id(),
        COUNTER.fetch_add(1, Ordering::Relaxed)
    ));
    must(fs::write(&path, bytes));
    let read = || {
        let reader = PositionedReader::open(&path, ReadLimits::default())?;
        let encoding = detect_source_encoding(&reader, EncodingChoice::Detect)?;
        let end = ByteOffset::new(bytes.len() as u64);
        let span = ByteSpan::new(encoding.content_start, end)?;
        read_text_prefix(&reader, span, encoding.encoding, max_bytes)
    };
    let prefix = read();
    let _ = fs::remove_file(&path);
    must(prefix)
}

fn highlight(rules: Vec<Matcher>, line: &TextPrefix) -> LineHighlights {
    let highlighter = must(Highlighter::new(rules, HighlightLimit::default()));
    must(highlighter.highlight(line))
}

/// The highlighted bytes of `text` as (start, end, rule).
fn spans(rules: Vec<Matcher>, text: &str) -> Vec<(u64, u64, usize)> {
    let highlights = highlight(rules, &line(text.as_bytes(), 1_000));
    assert!(!highlights.partial);
    triples(&highlights)
}

fn triples(highlights: &LineHighlights) -> Vec<(u64, u64, usize)> {
    highlights
        .spans
        .iter()
        .map(|found| (found.span.start().get(), found.span.end().get(), found.rule))
        .collect()
}

#[test]
fn every_match_of_every_rule_is_highlighted_in_line_order() {
    let rules = vec![literal("bb"), regex("a+")];
    assert_eq!(spans(rules, "aa bb c a"), [(0, 2, 1), (3, 5, 0), (8, 9, 1)]);
}

#[test]
fn a_line_without_a_match_has_no_highlights() {
    assert_eq!(spans(vec![literal("x")], "nothing"), []);
    assert_eq!(spans(vec![literal("x")], ""), []);
    assert_eq!(spans(Vec::new(), "nothing"), []);
}

#[test]
fn the_earlier_rule_wins_where_two_overlap() {
    // "error 42" by one rule, "42 ms" by the other.
    let text = "error 42 ms";
    let first = || regex(r"error \d+");
    let second = || regex(r"\d+ ms");
    assert_eq!(
        spans(vec![first(), second()], text),
        [(0, 8, 0), (8, 11, 1)]
    );
    assert_eq!(
        spans(vec![second(), first()], text),
        [(0, 6, 1), (6, 11, 0)]
    );
}

#[test]
fn a_later_rule_keeps_what_is_left_on_both_sides() {
    let rules = vec![literal("cd"), literal("abcdef")];
    assert_eq!(spans(rules, "abcdef"), [(0, 2, 1), (2, 4, 0), (4, 6, 1)]);
    let rules = vec![literal("abcdef"), literal("cd")];
    assert_eq!(spans(rules, "abcdef"), [(0, 6, 0)]);
}

#[test]
fn three_rules_share_one_place_by_their_order() {
    let rules = vec![literal("c"), literal("bcd"), literal("abcde")];
    assert_eq!(
        spans(rules, "abcde"),
        [(0, 1, 2), (1, 2, 1), (2, 3, 0), (3, 4, 1), (4, 5, 2)]
    );
}

#[test]
fn touching_matches_of_one_rule_are_one_span() {
    assert_eq!(
        spans(vec![literal("ab")], "ababab ab"),
        [(0, 6, 0), (7, 9, 0)]
    );
    // Matches of two rules stay apart.
    let rules = vec![literal("a"), literal("b")];
    assert_eq!(spans(rules, "ab"), [(0, 1, 0), (1, 2, 1)]);
}

#[test]
fn an_empty_match_highlights_nothing() {
    assert_eq!(spans(vec![regex("x*")], "axxb"), [(1, 3, 0)]);
}

#[test]
fn spans_are_source_bytes_in_every_encoding() {
    let text = "é€ error 😀";
    let rules = || vec![literal("error"), literal("😀"), literal("é")];
    assert_eq!(spans(rules(), text), [(0, 2, 2), (6, 11, 0), (12, 16, 1)]);
    let mut utf16 = b"\xFF\xFE".to_vec();
    utf16.extend(text.encode_utf16().flat_map(u16::to_le_bytes));
    let highlights = highlight(rules(), &line(&utf16, 1_000));
    assert_eq!(triples(&highlights), [(2, 4, 2), (8, 18, 0), (20, 24, 1)]);
}

#[test]
fn only_the_start_of_a_long_line_is_examined_and_this_is_said() {
    let limit = must(HighlightLimit::new(5));
    let highlighter = must(Highlighter::new(vec![literal("ab")], limit));
    let whole = must(highlighter.highlight(&line(b"ab ab", 100)));
    assert_eq!((triples(&whole).len(), whole.partial), (2, false));
    let cut = must(highlighter.highlight(&line(b"ab  ab", 100)));
    assert_eq!((triples(&cut), cut.partial), (vec![(0, 2, 0)], true));
}

#[test]
fn the_cut_never_splits_a_character() {
    let limit = must(HighlightLimit::new(4));
    // The sign's three bytes would end at 5: it is left out whole.
    let highlighter = must(Highlighter::new(vec![regex(".+")], limit));
    let cut = must(highlighter.highlight(&line("ab€cd".as_bytes(), 100)));
    assert_eq!((triples(&cut), cut.partial), (vec![(0, 2, 0)], true));
}

#[test]
fn a_line_read_only_in_part_is_partial_too() {
    let read = line(b"ab cd ef", 4);
    assert!(read.truncated);
    let highlights = highlight(vec![literal("ab")], &read);
    assert!(highlights.partial);
    assert_eq!(triples(&highlights), [(0, 2, 0)]);
}

#[test]
fn the_number_of_rules_is_limited() {
    let rules = |count| vec![literal("a"); count];
    let new = |count| Highlighter::new(rules(count), HighlightLimit::default());
    assert!(new(MAX_HIGHLIGHT_RULES).is_ok());
    let error = new(MAX_HIGHLIGHT_RULES + 1).expect_err("too many");
    assert!(error.to_string().contains("rules"), "{error}");
    // The last rule is told apart from all others.
    let mut many = vec![literal("z"); MAX_HIGHLIGHT_RULES - 1];
    many.push(literal("a"));
    assert_eq!(spans(many, "a"), [(0, 1, MAX_HIGHLIGHT_RULES - 1)]);
}

#[test]
fn the_length_limit_is_validated() {
    assert_eq!(HighlightLimit::default().get(), DEFAULT_MAX_HIGHLIGHT_LEN);
    assert!(HighlightLimit::new(MAX_HIGHLIGHT_LEN_CEILING).is_ok());
    for bad in [0, MAX_HIGHLIGHT_LEN_CEILING + 1] {
        assert!(HighlightLimit::new(bad).is_err());
    }
}

#[test]
fn decoded_text_is_highlighted_like_a_line_of_a_file() {
    let rules = || vec![literal("b"), regex("[a-c]+")];
    let text = "x abc äb";
    let highlighter = must(Highlighter::new(rules(), HighlightLimit::default()));
    let ranges = highlighter.ranges_in(text);
    assert_eq!(ranges, [(1, 2..3), (0, 3..4), (1, 4..5), (0, 8..9)]);
    let spans = highlight(rules(), &line(text.as_bytes(), 100)).spans;
    let same: Vec<_> = spans
        .iter()
        .map(|span| {
            let range = span.span.start().get() as usize..span.span.end().get() as usize;
            (span.rule, range)
        })
        .collect();
    assert_eq!(ranges, same);

    let limit = must(HighlightLimit::new(4));
    let highlighter = must(Highlighter::new(rules(), limit));
    assert_eq!(highlighter.ranges_in(text), [(1, 2..3), (0, 3..4)]);
}
