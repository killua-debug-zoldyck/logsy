use logsy_search::{MAX_QUERY_PATTERNS, PatternError, RegexLimits, SearchConfig};
use logsy_workspace::{RedactionProblem, RedactionRule, RedactionRules};

use crate::support::{Source, literal, must, record, regex, rules};

fn refused(rules: Vec<RedactionRule>, limits: &RegexLimits) -> (Option<usize>, RedactionProblem) {
    match RedactionRules::new(rules, limits, SearchConfig::default()) {
        Ok(_) => panic!("accepted"),
        Err(error) => {
            assert!(!error.to_string().is_empty());
            (error.rule, error.problem)
        }
    }
}

#[test]
fn redaction_without_a_rule_is_refused_not_a_raw_export_in_disguise() {
    assert_eq!(
        refused(Vec::new(), &RegexLimits::default()),
        (None, RedactionProblem::NoRules)
    );
}

#[test]
fn each_rule_is_checked_like_a_search_pattern() {
    let limits = RegexLimits::default();
    let fine = || literal("a", "b");
    assert!(matches!(
        refused(vec![fine(), regex("(", "x")], &limits),
        (
            Some(1),
            RedactionProblem::Pattern(PatternError::InvalidRegex { .. })
        )
    ));
    assert_eq!(
        refused(vec![literal("", "x")], &limits),
        (Some(0), RedactionProblem::Pattern(PatternError::Empty))
    );
    let small = must(RegexLimits::new(1024, 1024));
    assert!(matches!(
        refused(vec![regex("\\w{50}", "x")], &small),
        (
            Some(0),
            RedactionProblem::Pattern(PatternError::RegexTooBig { limit: 1024 })
        )
    ));
    // A line break in a replacement would change the record's lines.
    for replacement in ["a\nb", "a\rb"] {
        assert_eq!(
            refused(vec![fine(), literal("a", replacement)], &limits),
            (Some(1), RedactionProblem::ReplacementHasLineBreak)
        );
    }
    let unnamed = RedactionRule {
        name: " ".to_owned(),
        ..fine()
    };
    assert!(matches!(
        refused(vec![unnamed], &limits),
        (Some(0), RedactionProblem::Name { .. })
    ));
    assert_eq!(
        refused(vec![fine(); MAX_QUERY_PATTERNS + 1], &limits),
        (
            None,
            RedactionProblem::TooManyRules {
                count: MAX_QUERY_PATTERNS + 1
            }
        )
    );
}

#[test]
fn empty_matches_redact_nothing() {
    let source = Source::new(b"abc\n");
    let rules = rules(vec![regex("x*", "[X]")]);
    assert!(source.preview(&[record(0, 3, 1, 1)], &rules).is_empty());
    must(source.export(&[record(0, 3, 1, 1)], &rules));
    assert_eq!(source.exported("records.redacted"), b"abc");
}
