//! Regex resource limits, rejected newline patterns and matches at read-chunk
//! (partition) boundaries.

use log_gen::{Encoding, LineEnding};
use logsy_search::{
    CaseSensitivity, DEFAULT_REGEX_DFA_SIZE_LIMIT, DEFAULT_REGEX_SIZE_LIMIT, LiteralPattern,
    MAX_REGEX_SIZE_LIMIT, MIN_REGEX_SIZE_LIMIT, Matcher, PatternError, RegexLimits, RegexPattern,
    SearchConfig, SearchError, compile_regex,
};

use crate::support::{TempDir, must, search_file};

fn compile(pattern: &str, limits: &RegexLimits) -> Result<Matcher, PatternError> {
    Matcher::regex(
        &RegexPattern {
            pattern: pattern.to_owned(),
            case: CaseSensitivity::Sensitive,
        },
        limits,
    )
}

fn limits(size_limit: usize, dfa_size_limit: usize) -> RegexLimits {
    must(RegexLimits::new(size_limit, dfa_size_limit), "limits")
}

#[test]
fn a_regex_above_the_size_limit_is_rejected_with_an_actionable_error() {
    let small = limits(MIN_REGEX_SIZE_LIMIT, DEFAULT_REGEX_DFA_SIZE_LIMIT);
    let result = compile("a{1000}", &small);
    let Err(error) = result else {
        panic!("compiled within {MIN_REGEX_SIZE_LIMIT} bytes");
    };
    assert_eq!(
        error,
        PatternError::RegexTooBig {
            limit: MIN_REGEX_SIZE_LIMIT
        }
    );
    let message = error.to_string();
    assert!(message.contains("too large"), "{message}");
    assert!(message.contains("simplify"), "says what to do: {message}");
    assert!(
        !message.contains("raise"),
        "advises no setting the window lacks: {message}"
    );

    assert!(
        compile("a{1000}", &RegexLimits::default()).is_ok(),
        "the same pattern fits the default limit"
    );
}

#[test]
fn a_pathological_regex_is_rejected_under_the_default_limit() {
    let result = compile(r"(\w{100}){100}", &RegexLimits::default());
    assert!(
        matches!(result, Err(PatternError::RegexTooBig { limit }) if limit == DEFAULT_REGEX_SIZE_LIMIT),
        "got {result:?}"
    );
}

#[test]
fn regex_limits_are_validated() {
    assert_eq!(
        RegexLimits::default(),
        limits(DEFAULT_REGEX_SIZE_LIMIT, DEFAULT_REGEX_DFA_SIZE_LIMIT)
    );
    for (size_limit, dfa_size_limit) in [
        (MIN_REGEX_SIZE_LIMIT - 1, DEFAULT_REGEX_DFA_SIZE_LIMIT),
        (MAX_REGEX_SIZE_LIMIT + 1, DEFAULT_REGEX_DFA_SIZE_LIMIT),
        (DEFAULT_REGEX_SIZE_LIMIT, MIN_REGEX_SIZE_LIMIT - 1),
        (DEFAULT_REGEX_SIZE_LIMIT, MAX_REGEX_SIZE_LIMIT + 1),
    ] {
        let result = RegexLimits::new(size_limit, dfa_size_limit);
        assert!(
            matches!(result, Err(SearchError::InvalidConfig { .. })),
            "{size_limit}, {dfa_size_limit}: {result:?}"
        );
    }
}

#[test]
fn regexes_that_need_a_line_break_are_rejected_with_an_explicit_message() {
    for pattern in [
        r"a\nb",
        r"\r\n",
        "a\nb",
        r"end\x0A",
        r"\u{000D}",
        r"[\n]",
        r"[\r\n]+",
        r"[a\n]",
        r"[\x00-\n]",
        r"a(?:\n|x)",
        r"(?i)a\x{0A}",
        r"x\n?",
    ] {
        let result = compile(pattern, &RegexLimits::default());
        let Err(error) = result else {
            panic!("{pattern:?} compiled");
        };
        assert_eq!(error, PatternError::ContainsLineTerminator, "{pattern:?}");
        assert!(error.to_string().contains("line break"), "{error}");
    }
}

#[test]
fn classes_that_merely_include_line_breaks_are_accepted() {
    // These can match LF among other characters, or exclude it; a line never
    // contains its terminator, so they cannot cross lines and are not
    // multiline patterns.
    for pattern in [
        r"\s+",
        r"[^x]",
        r"(?s).",
        r"[\s\S]",
        r"\W",
        r"[^\n]+",
        r"[^\r\n]*$",
        r"[\x00-\x7F]",
    ] {
        assert!(
            compile(pattern, &RegexLimits::default()).is_ok(),
            "{pattern:?} was rejected"
        );
    }
}

#[test]
fn matches_on_every_side_of_every_chunk_boundary_are_found_once() {
    // "key=" sits at every offset modulo the chunk lengths below, so some
    // match straddles each read-chunk boundary.
    let mut contents = String::new();
    for padding in 0..40 {
        contents.push_str(&"x".repeat(padding));
        contents.push_str("key=1\r\n");
    }
    for encoding in [Encoding::Utf8, Encoding::Utf16Le, Encoding::Utf16Be] {
        let bytes = encode(&contents, encoding);
        let dir = TempDir::new("partition");
        let path = dir.file("f.log", &bytes);
        let regex = must(compile(r"key=\d", &RegexLimits::default()), "compile regex");
        let literal = must(
            Matcher::literal(&LiteralPattern {
                text: "key=1".to_owned(),
                case: CaseSensitivity::Sensitive,
                whole_word: false,
            }),
            "compile literal",
        );
        for matcher in [&regex, &literal] {
            let (whole, _) = search_file(&path, matcher, SearchConfig::default());
            assert_eq!(whole.len(), 40, "{encoding:?}");
            for chunk_len in [1, 2, 3, 5, 8, 13] {
                let config = must(SearchConfig::new(chunk_len, 4096), "config");
                let (found, _) = search_file(&path, matcher, config);
                assert_eq!(found, whole, "{encoding:?}, chunk length {chunk_len}");
            }
        }
    }
}

fn encode(text: &str, encoding: Encoding) -> Vec<u8> {
    match encoding {
        Encoding::Utf8 | Encoding::Utf8Bom => text.as_bytes().to_vec(),
        Encoding::Utf16Le => {
            let mut bytes = vec![0xFF, 0xFE];
            bytes.extend(text.encode_utf16().flat_map(u16::to_le_bytes));
            bytes
        }
        Encoding::Utf16Be => {
            let mut bytes = vec![0xFE, 0xFF];
            bytes.extend(text.encode_utf16().flat_map(u16::to_be_bytes));
            bytes
        }
    }
}

#[test]
fn a_regex_search_of_a_generated_file_is_chunking_independent() {
    let dir = TempDir::new("partition-gen");
    let (path, _) = dir.generated(Encoding::Utf16Le, LineEnding::Mixed, 32 * 1024);
    let matcher = must(
        compile(r"ProcessingTime=\d+ms", &RegexLimits::default()),
        "compile",
    );
    let (whole, _) = search_file(&path, &matcher, SearchConfig::default());
    assert!(!whole.is_empty());
    for chunk_len in [3, 7, 4096] {
        let config = must(SearchConfig::new(chunk_len, 1 << 20), "config");
        assert_eq!(search_file(&path, &matcher, config).0, whole);
    }
}

#[test]
fn compile_regex_gives_named_captures_with_the_same_checks_as_search() {
    let limits = RegexLimits::default();
    let named = RegexPattern {
        pattern: r"id=(?<id>\d+)".to_owned(),
        case: CaseSensitivity::Sensitive,
    };
    let regex = must(compile_regex(&named, &limits), "compile");
    let captured = regex
        .captures("x id=42 y")
        .and_then(|found| found.name("id"));
    assert_eq!(captured.map(|group| group.as_str()), Some("42"));

    let needs_break = RegexPattern {
        pattern: r"a\nb".to_owned(),
        case: CaseSensitivity::Sensitive,
    };
    assert_eq!(
        compile_regex(&needs_break, &limits).err(),
        Some(PatternError::ContainsLineTerminator)
    );
    assert_eq!(
        compile_regex(&RegexPattern::default(), &limits).err(),
        Some(PatternError::Empty)
    );
}
