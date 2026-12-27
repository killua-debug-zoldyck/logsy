use logsy_document::DocumentErrorKind;
use logsy_search::{MAX_QUERY_PATTERNS, PatternError, RegexLimits};
use logsy_workspace::{MAX_SEARCH_PROFILE_LEN, SearchProfile, SearchProfileProblem};

use crate::support::{literal, must, parse, refused, regex};

const HEADER: &str = "schema_version = 1\nname = \"x\"\n";

#[test]
fn a_newer_or_missing_version_is_refused_before_anything_else() {
    for (text, word) in [
        ("schema_version = 2\nscope = \"all\"\n", "newer"),
        ("name = \"x\"\n", "missing"),
    ] {
        let error = refused(text);
        assert_eq!(
            error.location().map(|at| at.key.as_str()),
            Some("schema_version")
        );
        assert!(error.to_string().contains(word), "{error}");
    }
}

#[test]
fn each_problem_names_its_key_and_line() {
    let include = "[[include]]\nliteral = \"a\"\n";
    for (body, key, line, word) in [
        (
            "colour = 1\n".to_owned() + include,
            "colour",
            3,
            "unknown key",
        ),
        (
            "[[include]]\nliteral = \"a\"\nwhole_wrod = true\n".to_owned(),
            "include[0].whole_wrod",
            5,
            "whole_word",
        ),
        (
            "[[include]]\nregex = \"a\"\nwhole_word = true\n".to_owned(),
            "include[0].whole_word",
            5,
            "ignore_case",
        ),
        (
            "[[include]]\nignore_case = true\n".to_owned(),
            "include[0]",
            3,
            "literal",
        ),
        (
            "[[include]]\nliteral = \"a\"\nregex = \"b\"\n".to_owned(),
            "include[0]",
            3,
            "literal",
        ),
        (
            "[[include]]\nliteral = 5\n".to_owned(),
            "include[0].literal",
            4,
            "string",
        ),
        (
            "[[include]]\nliteral = \"a\"\nignore_case = \"no\"\n".to_owned(),
            "include[0].ignore_case",
            5,
            "boolean",
        ),
        (
            "[[include]]\nliteral = \"\"\n".to_owned(),
            "include[0].literal",
            4,
            "empty",
        ),
        (
            include.to_owned() + "[[exclude]]\nregex = \"a(\"\n",
            "exclude[0].regex",
            6,
            "not valid",
        ),
        (
            include.to_owned() + "[[include]]\nregex = 'a\\nb'\n",
            "include[1].regex",
            6,
            "line break",
        ),
    ] {
        let error = refused(&format!("{HEADER}{body}"));
        let at = must(error.location().ok_or(format!("no location: {error}")));
        assert_eq!(at.key, key, "{error}");
        assert_eq!(at.at.map(|at| at.line), Some(line), "{error}");
        assert!(error.to_string().contains(word), "{word:?} not in {error}");
    }
}

#[test]
fn a_profile_needs_a_name_and_an_include_pattern() {
    for (text, key) in [
        ("schema_version = 1\n[[include]]\nliteral = \"a\"\n", "name"),
        (
            "schema_version = 1\nname = \" \"\n[[include]]\nliteral = \"a\"\n",
            "name",
        ),
        (HEADER, "include"),
        (
            "schema_version = 1\nname = \"x\"\n[[exclude]]\nliteral = \"a\"\n",
            "include",
        ),
    ] {
        let error = refused(text);
        assert_eq!(
            error.location().map(|at| at.key.as_str()),
            Some(key),
            "{error}"
        );
    }
}

#[test]
fn patterns_compile_within_the_callers_limits() {
    let text = format!("{HEADER}[[include]]\nregex = '\\w{{50}}'\n");
    assert!(parse(&text).is_ok());
    let small = must(RegexLimits::new(1024, 1024));
    let error = SearchProfile::parse(&text, &small).expect_err("too large");
    assert!(
        matches!(
            error.problem(),
            Some(SearchProfileProblem::Pattern(PatternError::RegexTooBig {
                limit: 1024
            }))
        ),
        "{error}"
    );
}

#[test]
fn the_number_of_patterns_is_limited_as_in_a_live_query() {
    let pattern = "[[include]]\nliteral = \"a\"\n";
    let most = format!("{HEADER}{}", pattern.repeat(MAX_QUERY_PATTERNS));
    assert!(parse(&most).is_ok());
    // Include and exclude patterns count together, and they are counted
    // before any is compiled: the invalid one is not what is reported.
    let error = refused(&format!("{most}[[exclude]]\nregex = \"(\"\n"));
    assert!(
        matches!(
            error.problem(),
            Some(SearchProfileProblem::TooManyPatterns { count }) if *count == MAX_QUERY_PATTERNS + 1
        ),
        "{error}"
    );
}

#[test]
fn an_oversized_text_is_refused_unparsed() {
    let error = refused(&"#".repeat(MAX_SEARCH_PROFILE_LEN + 1));
    assert!(
        matches!(
            error.problem(),
            Some(SearchProfileProblem::Document(
                DocumentErrorKind::TooLarge { .. }
            ))
        ),
        "{error}"
    );
}

#[test]
fn a_profile_whose_text_could_not_be_read_back_is_refused_when_made() {
    let limits = RegexLimits::default();
    let new = |len| SearchProfile::new("x", vec![literal(&"a".repeat(len))], vec![], &limits);
    let fits = must(new(MAX_SEARCH_PROFILE_LEN / 2));
    assert!(parse(&fits.to_text()).is_ok());
    let error = new(MAX_SEARCH_PROFILE_LEN).expect_err("too large");
    assert!(
        matches!(
            error.problem(),
            Some(SearchProfileProblem::Document(
                DocumentErrorKind::TooLarge { .. }
            ))
        ),
        "{error}"
    );
}

#[test]
fn a_profile_made_in_the_application_is_checked_the_same_way() {
    let limits = RegexLimits::default();
    let new = |name, include, exclude| SearchProfile::new(name, include, exclude, &limits);
    for (result, key) in [
        (new("", vec![literal("a")], vec![]), "name"),
        (new("a\nb", vec![literal("a")], vec![]), "name"),
        (new("x", vec![], vec![literal("a")]), "include"),
        (
            new("x", vec![literal("a"), regex("(")], vec![]),
            "include[1].regex",
        ),
        (
            new("x", vec![literal("a")], vec![literal("")]),
            "exclude[0].literal",
        ),
        (
            new("x", vec![literal("a"); MAX_QUERY_PATTERNS + 1], vec![]),
            "include",
        ),
    ] {
        let error = result.expect_err(key);
        assert_eq!(
            error.location().map(|at| at.key.as_str()),
            Some(key),
            "{error}"
        );
    }
}
