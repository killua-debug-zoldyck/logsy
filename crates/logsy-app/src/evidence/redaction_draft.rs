//! Redaction rules as the user edits them in the evidence dialog:
//! not checked until a preview compiles them.

use logsy_search::MAX_QUERY_PATTERNS;
use logsy_workspace::{PatternDisclosure, RedactionRule};

use crate::SearchInput;

/// What replaces a match of a new rule, until the user changes it.
const REPLACEMENT: &str = "[REDACTED]";

/// The rules, in the order the manifest numbers them.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RedactionDraft {
    /// The rules.
    pub rules: Vec<DraftRedaction>,
}

/// One rule as the user edits it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DraftRedaction {
    /// What the rule is for. It is written to the manifest, so it must not
    /// hold the secret.
    pub name: String,
    /// What to find, as in the search bar.
    pub input: SearchInput,
    /// What is written instead of each match.
    pub replacement: String,
    /// Whether the manifest shows the pattern; `None` until the user says,
    /// since a pattern is often the secret itself.
    pub disclosure: Option<PatternDisclosure>,
}

impl RedactionDraft {
    /// Adds a rule at the end, unless there are as many as can run. Returns
    /// whether it did.
    pub fn add(&mut self) -> bool {
        if self.rules.len() >= MAX_QUERY_PATTERNS {
            return false;
        }
        self.rules.push(DraftRedaction {
            name: format!("rule {}", self.rules.len() + 1),
            input: SearchInput::default(),
            replacement: REPLACEMENT.to_owned(),
            disclosure: None,
        });
        true
    }

    /// Removes rule `index`. Returns whether there was one.
    pub fn remove(&mut self, index: usize) -> bool {
        let is_there = index < self.rules.len();
        if is_there {
            self.rules.remove(index);
        }
        is_there
    }

    /// The rules as they are compiled.
    ///
    /// # Errors
    ///
    /// Names the first rule for which the user has not said whether the
    /// manifest shows its pattern.
    pub(crate) fn rules(&self) -> Result<Vec<RedactionRule>, String> {
        let rules = self.rules.iter().enumerate().map(|(index, rule)| {
            let disclosure = rule.disclosure.ok_or_else(|| {
                format!(
                    "Rule {}: choose whether the manifest shows its pattern.",
                    index + 1
                )
            })?;
            Ok(RedactionRule {
                name: rule.name.clone(),
                pattern: rule.input.pattern(),
                replacement: rule.replacement.clone(),
                disclosure,
            })
        });
        rules.collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_rule_is_named_and_says_nothing_about_its_pattern() {
        let mut draft = RedactionDraft::default();
        assert!(draft.add());
        assert!(draft.add());
        assert_eq!(draft.rules[1].name, "rule 2");
        assert_eq!(draft.rules[1].replacement, "[REDACTED]");
        assert_eq!(draft.rules[1].disclosure, None);
    }

    #[test]
    fn no_more_rules_are_added_than_can_run() {
        let mut draft = RedactionDraft::default();
        while draft.add() {}
        assert_eq!(draft.rules.len(), MAX_QUERY_PATTERNS);
        assert!(draft.remove(0));
        assert!(!draft.remove(MAX_QUERY_PATTERNS));
        assert_eq!(draft.rules.len(), MAX_QUERY_PATTERNS - 1);
    }

    #[test]
    fn a_rule_without_a_disclosure_is_named_and_none_is_compiled() {
        let mut draft = RedactionDraft::default();
        draft.add();
        draft.add();
        draft.rules[0].disclosure = Some(PatternDisclosure::Withhold);
        assert_eq!(
            draft.rules(),
            Err("Rule 2: choose whether the manifest shows its pattern.".to_owned())
        );
        draft.rules[1].disclosure = Some(PatternDisclosure::Write);
        draft.rules[1].input.text = "token=".to_owned();
        let rules = draft.rules().unwrap_or_default();
        assert_eq!(rules.len(), 2);
        assert_eq!(rules[1].disclosure, PatternDisclosure::Write);
        assert_eq!(rules[1].pattern, draft.rules[1].input.pattern());
    }
}
