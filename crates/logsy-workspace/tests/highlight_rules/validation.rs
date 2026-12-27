use logsy_document::DocumentErrorKind;
use logsy_search::{MAX_HIGHLIGHT_RULES, PatternError, RegexLimits};
use logsy_workspace::{
    HighlightRules, HighlightRulesProblem, HighlightStyle, MAX_HIGHLIGHT_RULES_LEN,
};

use crate::support::{literal, must, parse, refused, regex};

const HEADER: &str = "schema_version = 1\nname = \"x\"\n";

#[test]
fn each_problem_names_its_key_and_line() {
    let good = "[[rule]]\nliteral = \"a\"\nstyle = \"notice\"\n";
    for (body, key, line, word) in [
        (format!("colour = 1\n{good}"), "colour", 3, "unknown key"),
        (
            "[[rule]]\nliteral = \"a\"\n".to_owned(),
            "rule[0].style",
            3,
            "missing",
        ),
        (
            "[[rule]]\nliteral = \"a\"\nstyle = \"red\"\n".to_owned(),
            "rule[0].style",
            5,
            "critical",
        ),
        (
            "[[rule]]\nstyle = \"notice\"\n".to_owned(),
            "rule[0]",
            3,
            "literal",
        ),
        (
            format!("{good}[[rule]]\nliteral = \"a\"\nregex = \"b\"\nstyle = \"notice\"\n"),
            "rule[1]",
            6,
            "literal",
        ),
        (
            format!("{good}[[rule]]\nregex = \"a(\"\nstyle = \"notice\"\n"),
            "rule[1].regex",
            7,
            "not valid",
        ),
        (
            "[[rule]]\nregex = \"a\"\nwhole_word = true\nstyle = \"notice\"\n".to_owned(),
            "rule[0].whole_word",
            5,
            "ignore_case",
        ),
        (
            "[[rule]]\nliteral = \"\"\nstyle = \"notice\"\n".to_owned(),
            "rule[0].literal",
            4,
            "empty",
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
fn a_newer_file_a_missing_name_and_no_rules_are_refused() {
    for (text, key, word) in [
        ("schema_version = 2\nx = 1\n", "schema_version", "newer"),
        ("schema_version = 1\n", "name", "missing"),
        ("schema_version = 1\nname = ' '\n", "name", "empty"),
        (HEADER, "rule", "at least one"),
    ] {
        let error = refused(text);
        assert_eq!(error.location().map(|at| at.key.as_str()), Some(key));
        assert!(error.to_string().contains(word), "{error}");
    }
}

#[test]
fn rules_are_counted_before_any_is_compiled() {
    let rule = "[[rule]]\nliteral = \"a\"\nstyle = \"notice\"\n";
    let most = format!("{HEADER}{}", rule.repeat(MAX_HIGHLIGHT_RULES));
    assert!(parse(&most).is_ok());
    let error = refused(&format!(
        "{most}[[rule]]\nregex = \"(\"\nstyle = \"notice\"\n"
    ));
    assert!(
        matches!(
            error.problem(),
            Some(HighlightRulesProblem::TooManyRules { count }) if *count == MAX_HIGHLIGHT_RULES + 1
        ),
        "{error}"
    );
}

#[test]
fn patterns_compile_within_the_callers_limits() {
    let text = format!("{HEADER}[[rule]]\nregex = '\\w{{50}}'\nstyle = 'notice'\n");
    assert!(parse(&text).is_ok());
    let small = must(RegexLimits::new(1024, 1024));
    let error = HighlightRules::parse(&text, &small).expect_err("too large");
    assert!(
        matches!(
            error.problem(),
            Some(HighlightRulesProblem::Pattern(PatternError::RegexTooBig {
                limit: 1024
            }))
        ),
        "{error}"
    );
}

#[test]
fn a_text_above_the_limit_is_refused_when_read_and_when_made() {
    let too_large = |problem: Option<&HighlightRulesProblem>| {
        matches!(
            problem,
            Some(HighlightRulesProblem::Document(
                DocumentErrorKind::TooLarge { .. }
            ))
        )
    };
    let error = refused(&"#".repeat(MAX_HIGHLIGHT_RULES_LEN + 1));
    assert!(too_large(error.problem()), "{error}");
    let long = "a".repeat(MAX_HIGHLIGHT_RULES_LEN);
    let made = HighlightRules::new(
        "x",
        vec![literal(&long, HighlightStyle::Notice)],
        &RegexLimits::default(),
    );
    let error = made.expect_err("too large");
    assert!(too_large(error.problem()), "{error}");
}

#[test]
fn rules_made_in_the_application_are_checked_the_same_way() {
    let good = || literal("a", HighlightStyle::Notice);
    for (name, rules, key) in [
        ("", vec![good()], "name"),
        ("x", vec![], "rule"),
        (
            "x",
            vec![good(), regex("(", HighlightStyle::Notice)],
            "rule[1].regex",
        ),
        ("x", vec![good(); MAX_HIGHLIGHT_RULES + 1], "rule"),
    ] {
        let error = HighlightRules::new(name, rules, &RegexLimits::default()).expect_err(key);
        assert_eq!(error.location().map(|at| at.key.as_str()), Some(key));
    }
}
