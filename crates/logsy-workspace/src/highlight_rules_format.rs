//! The text format of highlight rules, documented in
//! `docs/how-it-works/file-formats.html`, "Highlight rules".

use logsy_document::{DocumentWriter, SCHEMA_VERSION_KEY, Section, read_document};
use logsy_search::RegexLimits;

use crate::highlight_rules::{Place, RULE};
use crate::pattern_format::{read_pattern, write_pattern};
use crate::{
    DefinitionError, HIGHLIGHT_RULES_SCHEMA_VERSION, HighlightRule, HighlightRules,
    HighlightRulesError, HighlightRulesProblem, HighlightStyle, MAX_HIGHLIGHT_RULES_LEN,
};

const NAME: &str = "name";
const STYLE: &str = "style";

pub(crate) fn parse_highlight_rules(
    text: &str,
    limits: &RegexLimits,
) -> Result<HighlightRules, HighlightRulesError> {
    read_document(
        text,
        MAX_HIGHLIGHT_RULES_LEN,
        HIGHLIGHT_RULES_SCHEMA_VERSION,
        |root| map_rules(root, limits),
    )
}

fn map_rules(
    root: &Section<'_, '_>,
    limits: &RegexLimits,
) -> Result<HighlightRules, HighlightRulesError> {
    root.reject_unknown_keys(&[SCHEMA_VERSION_KEY, NAME, RULE])?;
    let name = root.required_string(NAME)?;
    let (sections, span) = root.tables(RULE)?;
    let locate = |place| match place {
        Place::Name => root.locate(NAME, Some(name.span.clone())),
        Place::Rules => root.locate(RULE, span.clone()),
        Place::Pattern { index, key } => match sections.get(index) {
            Some(section) => section.locate(key, section.value_span(key)),
            None => root.locate(RULE, None),
        },
    };
    let rules = sections
        .iter()
        .map(map_rule)
        .collect::<Result<Vec<_>, _>>()?;
    HighlightRules::checked(name.value, rules, limits, locate)
}

fn map_rule(section: &Section<'_, '_>) -> Result<HighlightRule, HighlightRulesError> {
    let pattern = read_pattern(section, &[STYLE], HighlightRulesProblem::NotOnePattern)?;
    let style = section.required_string(STYLE)?;
    Ok(HighlightRule {
        pattern,
        style: HighlightStyle::from_name(style.value).ok_or_else(|| DefinitionError::Invalid {
            location: section.locate(STYLE, Some(style.span)),
            problem: HighlightRulesProblem::UnknownStyle,
        })?,
    })
}

pub(crate) fn write_highlight_rules(rules: &HighlightRules) -> String {
    let mut document = DocumentWriter::new(HIGHLIGHT_RULES_SCHEMA_VERSION);
    document.string(NAME, rules.name());
    for rule in rules.rules() {
        document.array_item(RULE);
        write_pattern(&mut document, &rule.pattern);
        document.string(STYLE, rule.style.name());
    }
    document.finish()
}
