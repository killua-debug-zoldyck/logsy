use logsy_search::MAX_HIGHLIGHT_RULES;
use logsy_workspace::{HighlightRule, HighlightRules, HighlightStyle};

use crate::SearchInput;

/// The name of highlight rules that the user has not named.
const UNNAMED: &str = "Highlights";

/// Highlight rules as the user edits them: not checked until they
/// are applied ([`Workbench::apply_highlights`](crate::Workbench::apply_highlights)).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HighlightDraft {
    /// The name of the set.
    pub name: String,
    /// The rules, the most important first.
    pub rules: Vec<DraftRule>,
}

/// One rule as the user edits it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DraftRule {
    /// What to find, as in the search bar.
    pub input: SearchInput,
    /// How it stands out.
    pub style: HighlightStyle,
}

impl Default for HighlightDraft {
    fn default() -> Self {
        Self {
            name: UNNAMED.to_owned(),
            rules: Vec::new(),
        }
    }
}

impl HighlightDraft {
    /// A draft of `rules`, or an empty one.
    pub fn of(rules: Option<&HighlightRules>) -> Self {
        let Some(rules) = rules else {
            return Self::default();
        };
        let drafted = rules.rules().iter().map(|rule| DraftRule {
            input: SearchInput::of_pattern(&rule.pattern),
            style: rule.style,
        });
        Self {
            name: rules.name().to_owned(),
            rules: drafted.collect(),
        }
    }

    /// Adds an empty rule at the end, the least important, unless there are
    /// as many as can run. Returns whether it did.
    pub fn add(&mut self) -> bool {
        if self.rules.len() >= MAX_HIGHLIGHT_RULES {
            return false;
        }
        self.rules.push(DraftRule {
            input: SearchInput::default(),
            style: HighlightStyle::Notice,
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

    /// Makes rule `index` more important by one place. Returns whether it
    /// moved.
    pub fn move_up(&mut self, index: usize) -> bool {
        let can_move = index > 0 && index < self.rules.len();
        if can_move {
            self.rules.swap(index - 1, index);
        }
        can_move
    }

    /// Makes rule `index` less important by one place. Returns whether it
    /// moved.
    pub fn move_down(&mut self, index: usize) -> bool {
        let can_move = index + 1 < self.rules.len();
        if can_move {
            self.rules.swap(index, index + 1);
        }
        can_move
    }

    /// The rules as they are checked and saved.
    pub(crate) fn rules(&self) -> Vec<HighlightRule> {
        let rules = self.rules.iter().map(|rule| HighlightRule {
            pattern: rule.input.pattern(),
            style: rule.style,
        });
        rules.collect()
    }
}
