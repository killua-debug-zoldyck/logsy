//! Literal matching semantics: case, whole words, non-overlapping matches and
//! rejected patterns.

use logsy_search::{CaseSensitivity, LiteralPattern, Matcher, PatternError};

use crate::support::{matches_in, must};

fn literal(text: &str, case: CaseSensitivity, whole_word: bool) -> Matcher {
    must(
        Matcher::literal(&LiteralPattern {
            text: text.to_owned(),
            case,
            whole_word,
        }),
        "compile",
    )
}

fn sensitive(text: &str) -> Matcher {
    literal(text, CaseSensitivity::Sensitive, false)
}

fn insensitive(text: &str) -> Matcher {
    literal(text, CaseSensitivity::Insensitive, false)
}

#[test]
fn case_sensitive_matches_only_the_exact_text() {
    assert_eq!(
        matches_in(&sensitive("Error"), "Error error ERROR Error"),
        vec![0..5, 18..23]
    );
}

#[test]
fn case_insensitive_matches_any_case() {
    assert_eq!(
        matches_in(&insensitive("error"), "Error error ERROR eRRoR"),
        vec![0..5, 6..11, 12..17, 18..23]
    );
}

#[test]
fn case_insensitive_matching_is_unicode_aware() {
    assert_eq!(matches_in(&insensitive("ärger"), "ÄRGER"), vec![0..6]);
    assert_eq!(matches_in(&insensitive("ΣΟΦΙΑ"), "σοφια"), vec![0..10]);
    assert_eq!(
        matches_in(&insensitive("k"), "\u{212A}"),
        vec![0..3],
        "the Kelvin sign lowercases to k; the match covers its 3 bytes"
    );
}

#[test]
fn matches_do_not_overlap_and_are_found_left_to_right() {
    assert_eq!(matches_in(&sensitive("aa"), "aaaaa"), vec![0..2, 2..4]);
    assert_eq!(matches_in(&insensitive("Aa"), "aAaA"), vec![0..2, 2..4]);
}

#[test]
fn whole_word_requires_non_word_characters_or_line_edges_around_the_match() {
    let matcher = literal("err", CaseSensitivity::Sensitive, true);
    let text = "err error _err err_ 1err err2 (err) éerr err";
    assert_eq!(matches_in(&matcher, text), vec![0..3, 31..34, 42..45]);
}

#[test]
fn a_rejected_word_candidate_does_not_hide_a_later_match() {
    let matcher = literal("ab", CaseSensitivity::Sensitive, true);
    assert_eq!(matches_in(&matcher, "xab ab"), vec![4..6]);
    let matcher = literal("aa", CaseSensitivity::Insensitive, true);
    assert_eq!(matches_in(&matcher, "aaa AA aa"), vec![4..6, 7..9]);
}

#[test]
fn whole_word_patterns_may_start_or_end_with_punctuation() {
    let matcher = literal("[warn]", CaseSensitivity::Sensitive, true);
    assert_eq!(matches_in(&matcher, "x[warn]y [warn]"), vec![1..7, 9..15]);
}

#[test]
fn an_empty_pattern_is_rejected() {
    let result = Matcher::literal(&LiteralPattern {
        text: String::new(),
        case: CaseSensitivity::Sensitive,
        whole_word: false,
    });
    assert!(matches!(result, Err(PatternError::Empty)), "got {result:?}");
}

#[test]
fn patterns_containing_line_terminators_are_rejected_with_an_explicit_message() {
    for text in ["a\nb", "a\r", "\r\n"] {
        let result = Matcher::literal(&LiteralPattern {
            text: text.to_owned(),
            case: CaseSensitivity::Insensitive,
            whole_word: false,
        });
        let Err(error) = result else {
            panic!("{text:?} was accepted");
        };
        assert!(
            matches!(error, PatternError::ContainsLineTerminator),
            "got {error:?}"
        );
        assert!(
            error.to_string().contains("line"),
            "message names the problem: {error}"
        );
    }
}
