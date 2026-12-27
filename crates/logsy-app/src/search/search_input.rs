use logsy_search::{
    CaseSensitivity, LiteralPattern, Matcher, PatternError, RegexLimits, RegexPattern,
};
use logsy_workspace::PatternSpec;

/// What the user looks for, as entered.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SearchInput {
    /// The text or the regular expression.
    pub text: String,
    /// Whether it is a regular expression.
    pub is_regex: bool,
    /// Whether letter case must match.
    pub case: CaseSensitivity,
    /// Whether only whole words count. It has no effect on a regular
    /// expression, which says it itself, with `\b`.
    pub whole_word: bool,
}

impl SearchInput {
    /// Compiles it. A large regular expression takes a while, so run it in a
    /// task.
    pub(super) fn compile(&self, limits: &RegexLimits) -> Result<Matcher, PatternError> {
        match self.pattern() {
            PatternSpec::Regex(pattern) => Matcher::regex(&pattern, limits),
            PatternSpec::Literal(pattern) => Matcher::literal(&pattern),
        }
    }

    /// The same as a pattern of a saved definition.
    pub(crate) fn pattern(&self) -> PatternSpec {
        if self.is_regex {
            PatternSpec::Regex(RegexPattern {
                pattern: self.text.clone(),
                case: self.case,
            })
        } else {
            PatternSpec::Literal(LiteralPattern {
                text: self.text.clone(),
                case: self.case,
                whole_word: self.whole_word,
            })
        }
    }

    /// What finds `pattern`, as if entered.
    pub(crate) fn of_pattern(pattern: &PatternSpec) -> Self {
        match pattern {
            PatternSpec::Regex(pattern) => Self {
                text: pattern.pattern.clone(),
                is_regex: true,
                case: pattern.case,
                whole_word: false,
            },
            PatternSpec::Literal(pattern) => Self {
                text: pattern.text.clone(),
                is_regex: false,
                case: pattern.case,
                whole_word: pattern.whole_word,
            },
        }
    }
}
