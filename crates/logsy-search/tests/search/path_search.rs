//! Searching a source by path: opening, encoding detection and open failures.

use std::ops::ControlFlow;

use logsy_io::{OpenFailure, ReadError};
use logsy_model::CancellationToken;
use logsy_search::{
    CaseSensitivity, LiteralPattern, Matcher, Query, SearchConfig, SearchError, SearchOutcome,
    search_path,
};

use crate::support::{TempDir, must, search_file};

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

#[test]
fn a_path_search_detects_the_encoding_and_matches_like_a_source_search() {
    let dir = TempDir::new("path");
    let mut bytes = vec![0xFF, 0xFE];
    bytes.extend("a key\r\nkey b\n".encode_utf16().flat_map(u16::to_le_bytes));
    let path = dir.file("utf16.log", &bytes);
    let matcher = literal("key");
    let (expected, _) = search_file(&path, &matcher, SearchConfig::default());
    let mut found = Vec::new();

    let outcome = must(
        search_path(
            &path,
            &Query::from(matcher.clone()),
            &SearchConfig::default(),
            &CancellationToken::new(),
            &mut |found_match| {
                found.push(found_match);
                ControlFlow::Continue(())
            },
        ),
        "search",
    );

    assert!(matches!(outcome, SearchOutcome::Complete(_)));
    assert_eq!(found.len(), 2);
    assert_eq!(found, expected);
    assert_eq!(found[0].matched.start().get(), 2 + 2 * 2, "after the BOM");
}

#[test]
fn a_missing_file_is_reported_with_its_reason() {
    let dir = TempDir::new("missing");
    let path = dir.file("present.log", b"").with_file_name("absent.log");

    let result = search_path(
        &path,
        &Query::from(literal("x")),
        &SearchConfig::default(),
        &CancellationToken::new(),
        &mut |_| ControlFlow::Continue(()),
    );

    let Err(SearchError::Read(error)) = result else {
        panic!("got {result:?}");
    };
    assert!(
        matches!(
            &error,
            ReadError::Open {
                reason: OpenFailure::NotFound,
                ..
            }
        ),
        "got {error:?}"
    );
}
