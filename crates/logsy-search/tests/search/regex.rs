//! Regex matching semantics against reference fixtures, and compile errors
//!.

use log_gen::{Encoding, LineEnding};
use logsy_search::{
    CaseSensitivity, LiteralPattern, Matcher, PatternError, RegexLimits, RegexPattern,
    SearchConfig, SearchMatch,
};

use crate::support::{TempDir, matches_in, must, search_file};

fn regex(pattern: &str, case: CaseSensitivity) -> Matcher {
    must(
        Matcher::regex(
            &RegexPattern {
                pattern: pattern.to_owned(),
                case,
            },
            &RegexLimits::default(),
        ),
        "compile",
    )
}

/// Reference fixtures: pattern, case, line text and the expected match
/// ranges, worked out by hand from the documented semantics (leftmost-first,
/// non-overlapping, anchors at line edges, empty matches reported).
/// Pattern, case, line text and expected match ranges.
type Fixture = (
    &'static str,
    CaseSensitivity,
    &'static str,
    &'static [(usize, usize)],
);

const FIXTURES: &[Fixture] = &[
    // Plain text and alternation: leftmost-first, the earlier alternative
    // wins at the same position.
    (
        "ERROR",
        CaseSensitivity::Sensitive,
        "INFO ERROR error",
        &[(5, 10)],
    ),
    ("ab|abc", CaseSensitivity::Sensitive, "abc", &[(0, 2)]),
    ("abc|ab", CaseSensitivity::Sensitive, "abc", &[(0, 3)]),
    // Case-insensitive, Unicode-aware.
    (
        "error",
        CaseSensitivity::Insensitive,
        "Error ERROR",
        &[(0, 5), (6, 11)],
    ),
    ("ärger", CaseSensitivity::Insensitive, "ÄRGER", &[(0, 6)]),
    // Anchors apply to the line, which excludes its terminator.
    (
        "^INFO",
        CaseSensitivity::Sensitive,
        "INFO x INFO",
        &[(0, 4)],
    ),
    (
        "done$",
        CaseSensitivity::Sensitive,
        "done, done",
        &[(6, 10)],
    ),
    ("^$", CaseSensitivity::Sensitive, "", &[(0, 0)]),
    // Greedy and lazy repetition.
    ("a.*b", CaseSensitivity::Sensitive, "a1b2b", &[(0, 5)]),
    ("a.*?b", CaseSensitivity::Sensitive, "a1b2b", &[(0, 3)]),
    // Character classes, including Unicode classes and digits.
    (
        r"\d{3}ms",
        CaseSensitivity::Sensitive,
        "took 187ms",
        &[(5, 10)],
    ),
    (
        r"\p{Greek}+",
        CaseSensitivity::Sensitive,
        "x σοφια y",
        &[(2, 12)],
    ),
    (
        r"[0-9a-f]{4}",
        CaseSensitivity::Sensitive,
        "id=9c3f6bcd",
        &[(3, 7), (7, 11)],
    ),
    // Word boundaries.
    (
        r"\berr\b",
        CaseSensitivity::Sensitive,
        "err error (err)",
        &[(0, 3), (11, 14)],
    ),
    // Non-overlapping matches.
    ("aa", CaseSensitivity::Sensitive, "aaaaa", &[(0, 2), (2, 4)]),
    // Empty matches are reported, once per position.
    (
        "x*",
        CaseSensitivity::Sensitive,
        "ab",
        &[(0, 0), (1, 1), (2, 2)],
    ),
    // Captures and named groups do not change the reported range.
    (
        r"(?P<key>\w+)=(\d+)",
        CaseSensitivity::Sensitive,
        "a=1 b=22",
        &[(0, 3), (4, 8)],
    ),
];

#[test]
fn regex_matches_equal_the_reference_fixtures() {
    for (pattern, case, text, expected) in FIXTURES {
        let found = matches_in(&regex(pattern, *case), text);
        let expected: Vec<_> = expected.iter().map(|&(start, end)| start..end).collect();
        assert_eq!(found, expected, "{pattern:?} in {text:?} ({case:?})");
    }
}

#[test]
fn invalid_regexes_are_rejected_with_a_message_naming_the_problem() {
    for (pattern, fragment) in [
        ("(unclosed", "unclosed group"),
        ("[a-", "unclosed character class"),
        ("a{2,1}", "invalid repetition"),
        (r"\p{NoSuchClass}", "Unicode property not found"),
    ] {
        let result = Matcher::regex(
            &RegexPattern {
                pattern: pattern.to_owned(),
                case: CaseSensitivity::Sensitive,
            },
            &RegexLimits::default(),
        );
        let Err(error) = result else {
            panic!("{pattern:?} compiled");
        };
        let PatternError::InvalidRegex { message } = &error else {
            panic!("{pattern:?}: {error:?}");
        };
        assert!(
            message.contains(fragment),
            "{pattern:?}: {message:?} does not mention {fragment:?}"
        );
        assert!(
            error.to_string().contains(message.as_str()),
            "the displayed error carries the compiler's explanation"
        );
    }
}

#[test]
fn an_empty_regex_is_rejected() {
    let result = Matcher::regex(
        &RegexPattern {
            pattern: String::new(),
            case: CaseSensitivity::Sensitive,
        },
        &RegexLimits::default(),
    );
    assert!(matches!(result, Err(PatternError::Empty)), "got {result:?}");
}

/// The matches of `matcher` in a `log-gen` file, as (line, matched) pairs.
fn located(matches: &[SearchMatch]) -> Vec<(u64, u64, u64)> {
    matches
        .iter()
        .map(|found| {
            (
                found.line_number,
                found.matched.start().get(),
                found.matched.end().get(),
            )
        })
        .collect()
}

#[test]
fn a_regex_alternation_finds_what_the_literal_searches_find_in_every_encoding() {
    for encoding in [Encoding::Utf8, Encoding::Utf16Le, Encoding::Utf16Be] {
        let dir = TempDir::new("regex-vs-literal");
        let (path, _) = dir.generated(encoding, LineEnding::Mixed, 64 * 1024);
        let mut expected = Vec::new();
        for word in ["ERROR", "WARN"] {
            let literal = must(
                Matcher::literal(&LiteralPattern {
                    text: word.to_owned(),
                    case: CaseSensitivity::Sensitive,
                    whole_word: false,
                }),
                "literal",
            );
            expected.extend(located(
                &search_file(&path, &literal, SearchConfig::default()).0,
            ));
        }
        expected.sort_unstable();
        assert!(expected.len() > 5, "the fixture has errors and warnings");

        let (found, _) = search_file(
            &path,
            &regex("ERROR|WARN", CaseSensitivity::Sensitive),
            SearchConfig::default(),
        );

        assert_eq!(located(&found), expected, "{encoding:?}");
    }
}
