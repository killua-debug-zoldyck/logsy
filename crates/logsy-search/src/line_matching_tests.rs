//! Matching a valid UTF-8 line in place gives exactly what decoding it first
//! gives: every match and every count, whatever the line and the query.

use std::fs;
use std::ops::ControlFlow;
use std::path::{Path, PathBuf};

use log_gen::{Encoding, GeneratorConfig, LineEnding, write_file};
use logsy_index::{LineStream, NextLine};
use logsy_io::{
    CowText, EncodingChoice, PositionedReader, ReadLimits, decode, decode_borrowed,
    detect_source_encoding,
};
use logsy_model::CancellationToken;

use crate::line_matching::LineMatching;
use crate::{
    CaseSensitivity, LiteralPattern, Matcher, Query, RegexLimits, RegexPattern, SearchConfig,
    SearchMatch, SearchSummary,
};

fn must<T, E: std::fmt::Display>(result: Result<T, E>, step: &str) -> T {
    result.unwrap_or_else(|error| panic!("{step}: {error}"))
}

/// A file in a fresh temp directory, removed when dropped.
struct TempFile(PathBuf);

impl TempFile {
    fn new(name: &str) -> Self {
        let dir =
            std::env::temp_dir().join(format!("logsy-line-matching-{}-{name}", std::process::id()));
        must(fs::create_dir_all(&dir), "create temp dir");
        Self(dir.join("source.log"))
    }

    fn with(name: &str, bytes: &[u8]) -> Self {
        let file = Self::new(name);
        must(fs::write(&file.0, bytes), "write");
        file
    }
}

impl Drop for TempFile {
    fn drop(&mut self) {
        if let Some(dir) = self.0.parent() {
            let _ = fs::remove_dir_all(dir);
        }
    }
}

fn literal(text: &str, case: CaseSensitivity, whole_word: bool) -> Matcher {
    must(
        Matcher::literal(&LiteralPattern {
            text: text.to_owned(),
            case,
            whole_word,
        }),
        "literal",
    )
}

fn regex(pattern: &str, case: CaseSensitivity) -> Matcher {
    must(
        Matcher::regex(
            &RegexPattern {
                pattern: pattern.to_owned(),
                case,
            },
            &RegexLimits::default(),
        ),
        "regex",
    )
}

fn queries() -> Vec<Query> {
    use CaseSensitivity::{Insensitive, Sensitive};
    let mut queries: Vec<Query> = vec![
        literal("INFO", Sensitive, false).into(),
        literal("info", Insensitive, false).into(),
        literal("zürich", Insensitive, false).into(),
        literal("東京", Sensitive, false).into(),
        literal("INFO", Sensitive, true).into(),
        literal("\u{FFFD}", Sensitive, false).into(),
        regex(r"\w+", Sensitive).into(),
        regex("東.|ü", Sensitive).into(),
        regex("x*", Sensitive).into(),
        regex(r"processingtime=\d+", Insensitive).into(),
        regex(r"^\S+ \S+ (ERROR|FATAL)\b", Sensitive).into(),
    ];
    queries.push(must(
        Query::new(
            vec![
                literal("INFO", Sensitive, false),
                regex("東京|ü", Sensitive),
            ],
            vec![literal("bad", Sensitive, false)],
        ),
        "query",
    ));
    queries
}

/// Lines of every kind, joined by LF and CRLF, with an empty line and a
/// final line without terminator.
fn crafted_text() -> Vec<u8> {
    let mut bytes = Vec::new();
    let lines: [&[u8]; 12] = [
        b"2026-01-01 00:00:00 INFO plain ascii line",
        "Zürich 東京 INFO café".as_bytes(),
        b"bad \xFF INFO inside",
        b"INFO\xFFINFO next to a match",
        b"\xC3INFO after a lead byte",
        b"INFO\xE6\x9D",
        b"",
        b"2026-01-01 00:00:01 ERROR INFOS info Info",
        "東京東京 x xx INFO_INFO INFO".as_bytes(),
        b"ProcessingTime=1062ms ok",
        "\u{FFFD} INFO in the source".as_bytes(),
        "a long line: INFO before the cut, then INFOINFO across it and Zürich 東京 at the end"
            .as_bytes(),
    ];
    for (index, line) in lines.iter().enumerate() {
        bytes.extend_from_slice(line);
        bytes.extend_from_slice(if index % 2 == 0 { b"\n" } else { b"\r\n" });
    }
    bytes.extend_from_slice("final INFO 東京 without terminator".as_bytes());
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

/// What one path found: every match, the counts, and how many lines it
/// borrowed.
#[derive(Debug, PartialEq, Eq)]
struct Found {
    matches: Vec<SearchMatch>,
    summary: SearchSummary,
}

/// Searches every line of `path` twice, in place where possible and decoded
/// first, and returns both, with the number of lines that were borrowed.
fn both_paths(path: &Path, query: &Query, config: &SearchConfig) -> (Found, Found, u64) {
    let reader = must(PositionedReader::open(path, ReadLimits::default()), "open");
    let encoding = must(
        detect_source_encoding(&reader, EncodingChoice::Detect),
        "detect",
    );
    let mut stream = must(
        LineStream::new(&reader, encoding, config.chunk_len(), config.max_line_len()),
        "stream",
    );
    let mut in_place = Found {
        matches: Vec::new(),
        summary: SearchSummary::default(),
    };
    let mut decoded = Found {
        matches: Vec::new(),
        summary: SearchSummary::default(),
    };
    let mut borrowed = 0;
    let mut matching = LineMatching::new(query, encoding.encoding);
    let cancel = CancellationToken::new();
    while let NextLine::Line(line) = must(stream.next_line(&cancel), "next line") {
        let origin = line.span.start();
        if matches!(
            decode_borrowed(encoding.encoding, line.bytes, origin),
            CowText::Borrowed { .. }
        ) {
            borrowed += 1;
        }
        let flow = must(
            matching.match_line(&line, &mut in_place.summary, &mut |found| {
                in_place.matches.push(found);
                ControlFlow::Continue(())
            }),
            "in place",
        );
        assert!(flow.is_continue());
        let text = CowText::Decoded(decode(encoding.encoding, line.bytes, origin));
        let flow = must(
            matching.match_text(&text, &line, &mut decoded.summary, &mut |found| {
                decoded.matches.push(found);
                ControlFlow::Continue(())
            }),
            "decoded",
        );
        assert!(flow.is_continue());
    }
    (in_place, decoded, borrowed)
}

fn assert_paths_agree(name: &str, path: &Path, config: &SearchConfig, expect_borrowed: bool) {
    let mut total = 0;
    for (index, query) in queries().iter().enumerate() {
        let (in_place, decoded, borrowed) = both_paths(path, query, config);
        assert_eq!(in_place, decoded, "{name}, query {index}");
        assert_eq!(borrowed > 0, expect_borrowed, "{name}: lines borrowed");
        total += in_place.matches.len();
    }
    assert!(total > 0, "{name}: nothing was compared");
}

fn small_lines() -> SearchConfig {
    must(SearchConfig::new(7, 40), "config")
}

#[test]
fn crafted_utf8_lines_give_the_same_matches_in_place_and_decoded() {
    let text = crafted_text();
    let file = TempFile::with("utf8", &text);
    assert_paths_agree("utf8", &file.0, &SearchConfig::default(), true);
    assert_paths_agree("utf8, cut lines", &file.0, &small_lines(), true);

    let mut with_bom = vec![0xEF, 0xBB, 0xBF];
    with_bom.extend_from_slice(&text);
    let file = TempFile::with("utf8-bom", &with_bom);
    assert_paths_agree("utf8 bom", &file.0, &SearchConfig::default(), true);
    assert_paths_agree("utf8 bom, cut lines", &file.0, &small_lines(), true);
}

#[test]
fn a_line_cut_inside_a_character_is_decoded_and_agrees() {
    // "東" takes bytes 4..7, so a cut at 5 bytes leaves an incomplete
    // character, which only decoding turns into U+FFFD.
    let file = TempFile::with("cut-char", "INFO東京 INFO\nINFO".as_bytes());
    let config = must(SearchConfig::new(3, 5), "config");
    let (in_place, decoded, _) = both_paths(
        &file.0,
        &literal("INFO", CaseSensitivity::Sensitive, false).into(),
        &config,
    );
    assert_eq!(in_place, decoded);
    assert_eq!(in_place.summary.truncated_lines, 1);
    assert_eq!(in_place.matches.len(), 2);
}

#[test]
fn utf16_lines_are_always_decoded_and_agree() {
    let text = crafted_text();
    for little_endian in [true, false] {
        let file = TempFile::with(
            &format!("utf16-{little_endian}"),
            &utf16(&text, little_endian),
        );
        assert_paths_agree("utf16", &file.0, &SearchConfig::default(), false);
        assert_paths_agree("utf16, cut lines", &file.0, &small_lines(), false);
    }
}

#[test]
fn generated_logs_give_the_same_matches_in_place_and_decoded() {
    let encodings = [
        Encoding::Utf8,
        Encoding::Utf8Bom,
        Encoding::Utf16Le,
        Encoding::Utf16Be,
    ];
    let endings = [LineEnding::Lf, LineEnding::CrLf, LineEnding::Mixed];
    for seed in 0..4_u64 {
        let encoding = encodings[seed as usize % encodings.len()];
        let line_ending = endings[seed as usize % endings.len()];
        let file = TempFile::new(&format!("generated-{seed}"));
        let config = GeneratorConfig {
            target_bytes: 96 * 1024,
            seed,
            encoding,
            line_ending,
            partial_final_record: true,
            ..GeneratorConfig::default()
        };
        must(write_file(&config, &file.0), "generate");
        let utf8 = matches!(encoding, Encoding::Utf8 | Encoding::Utf8Bom);
        assert_paths_agree(
            &format!("seed {seed}"),
            &file.0,
            &SearchConfig::default(),
            utf8,
        );
    }
}
