//! Several patterns in one query: include and exclude precedence and exact
//! expected result sets.

use log_gen::{Encoding, LineEnding};
use logsy_search::{
    CaseSensitivity, LiteralPattern, MAX_QUERY_PATTERNS, Matcher, Query, RegexLimits, RegexPattern,
    SearchConfig, SearchError, SearchMatch,
};

use crate::support::{TempDir, must, search_file, search_query};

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

fn regex(pattern: &str) -> Matcher {
    must(
        Matcher::regex(
            &RegexPattern {
                pattern: pattern.to_owned(),
                case: CaseSensitivity::Sensitive,
            },
            &RegexLimits::default(),
        ),
        "compile",
    )
}

fn query(include: Vec<Matcher>, exclude: Vec<Matcher>) -> Query {
    must(Query::new(include, exclude), "query")
}

/// (line number, pattern index, matched start, matched end) of each match.
fn located(found: &[SearchMatch]) -> Vec<(u64, usize, u64, u64)> {
    found
        .iter()
        .map(|found| {
            (
                found.line_number,
                found.pattern,
                found.matched.start().get(),
                found.matched.end().get(),
            )
        })
        .collect()
}

/// Offsets: line 1 is 0..17, line 2 is 18..36, line 3 is 37..50, line 4 is
/// 51..67, line 5 is 68..80.
const LOG: &[u8] = b"ERROR disk full x\n\
WARN disk slow DBG\n\
ERROR timeout\n\
INFO all good ok\n\
WARN ERROR x\n";

#[test]
fn a_line_is_a_result_when_any_include_matches_and_no_exclude_does() {
    let dir = TempDir::new("query-precedence");
    let path = dir.file("f.log", LOG);

    let found = search_query(
        &path,
        &query(
            vec![literal("ERROR"), literal("WARN")],
            vec![literal("timeout")],
        ),
    );

    assert_eq!(
        located(&found),
        vec![
            (1, 0, 0, 5),
            (2, 1, 18, 22),
            // Line 3 matches ERROR but also the exclude: exclude wins.
            (5, 1, 68, 72),
            (5, 0, 73, 78),
        ]
    );
}

#[test]
fn matches_of_several_includes_are_ordered_by_position_then_pattern() {
    let dir = TempDir::new("query-order");
    let path = dir.file("f.log", b"abcd\n");

    let found = search_query(
        &path,
        &query(vec![literal("bc"), literal("abc"), regex("b")], vec![]),
    );

    // Overlapping matches of different patterns are all reported.
    assert_eq!(
        located(&found),
        vec![(1, 1, 0, 3), (1, 2, 1, 2), (1, 0, 1, 3)]
    );
}

#[test]
fn an_exclude_that_matches_anywhere_in_the_line_removes_it() {
    let dir = TempDir::new("query-exclude");
    let path = dir.file("f.log", LOG);

    let found = search_query(
        &path,
        &query(vec![regex("disk")], vec![regex("DBG$"), literal("nothing")]),
    );

    assert_eq!(located(&found), vec![(1, 0, 6, 10)]);
}

#[test]
fn a_single_pattern_query_equals_a_plain_search() {
    let dir = TempDir::new("query-single");
    let path = dir.file("f.log", LOG);
    let (plain, _) = search_file(&path, &literal("ERROR"), SearchConfig::default());

    let found = search_query(&path, &Query::from(literal("ERROR")));

    assert_eq!(found, plain);
    assert!(found.iter().all(|found| found.pattern == 0));
}

#[test]
fn queries_need_an_include_and_a_bounded_number_of_patterns() {
    assert!(matches!(
        Query::new(vec![], vec![literal("x")]),
        Err(SearchError::InvalidConfig { .. })
    ));
    let too_many = (0..=MAX_QUERY_PATTERNS).map(|_| literal("x")).collect();
    assert!(matches!(
        Query::new(too_many, vec![]),
        Err(SearchError::InvalidConfig { .. })
    ));
    let at_limit: Vec<_> = (0..MAX_QUERY_PATTERNS - 1).map(|_| literal("x")).collect();
    assert!(Query::new(at_limit, vec![literal("y")]).is_ok());
}

#[test]
fn a_generated_log_gives_exactly_the_set_of_an_independent_filter() {
    for encoding in [Encoding::Utf8, Encoding::Utf16Le] {
        let dir = TempDir::new("query-generated");
        let (path, _) = dir.generated(encoding, LineEnding::Mixed, 64 * 1024);
        let config = SearchConfig::default();
        // Independent reference: lines with an ERROR or WARN match, minus
        // lines containing "worker-1", from three single-pattern searches.
        let (errors, _) = search_file(&path, &literal("ERROR"), config);
        let (warnings, _) = search_file(&path, &literal("WARN"), config);
        let (excluded, _) = search_file(&path, &literal("worker-1"), config);
        let excluded_lines: Vec<u64> = excluded.iter().map(|found| found.line_number).collect();
        let mut expected: Vec<_> = errors
            .iter()
            .map(|found| (0, found))
            .chain(warnings.iter().map(|found| (1, found)))
            .filter(|(_, found)| !excluded_lines.contains(&found.line_number))
            .map(|(pattern, found)| {
                (
                    found.line_number,
                    pattern,
                    found.matched.start().get(),
                    found.matched.end().get(),
                )
            })
            .collect();
        expected.sort_unstable_by_key(|&(line, pattern, start, end)| (line, start, end, pattern));
        assert!(expected.len() > 5, "the fixture has results");
        assert!(
            expected.len() < errors.len() + warnings.len(),
            "the exclude removes some"
        );

        let found = search_query(
            &path,
            &query(
                vec![literal("ERROR"), literal("WARN")],
                vec![literal("worker-1")],
            ),
        );

        assert_eq!(located(&found), expected, "{encoding:?}");
    }
}

#[test]
fn a_query_tests_one_text_with_the_same_precedence() {
    let query = query(
        vec![literal("error"), regex(r"^fail")],
        vec![literal("ignored")],
    );

    assert!(query.is_match("an error here"));
    assert!(query.is_match("failure"));
    assert!(!query.is_match("an error, ignored"));
    assert!(!query.is_match("all good"));
    assert!(!query.is_match(""));
}
