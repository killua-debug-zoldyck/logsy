use std::error::Error;
use std::fmt;

use logsy_search::{MAX_QUERY_PATTERNS, Matcher, PatternError, RegexLimits, SearchConfig};

use crate::PatternSpec;
use crate::document_name::name_problem;

/// One kind of secret and what replaces it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RedactionRule {
    /// What the rule is for, such as `customer name`. It is written to the
    /// manifest, so it must not contain the secret.
    pub name: String,
    /// What to find, as in a search: on one physical line.
    pub pattern: PatternSpec,
    /// The text written instead of each match. It may be empty.
    pub replacement: String,
    /// Whether the manifest shows the pattern.
    pub disclosure: PatternDisclosure,
}

/// Whether a redacted export's manifest shows a rule's pattern. A pattern
/// often *is* the secret, such as the literal name of a customer, so there is
/// no default: whoever makes the rule decides.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PatternDisclosure {
    /// Write the pattern, for patterns that describe a secret's form.
    Write,
    /// Say only that the pattern is withheld.
    Withhold,
}

/// Validated redaction rules, ready to run.
///
/// The patterns are compiled by `logsy-search` like a search's. They run on
/// each physical line of a record, so **a secret split over two lines is not
/// found**, and neither is one in a form the rules do not describe: check the
/// preview.
#[derive(Clone, Debug)]
pub struct RedactionRules {
    rules: Vec<RedactionRule>,
    matchers: Vec<Matcher>,
    config: SearchConfig,
}

impl RedactionRules {
    /// Compiles `rules` within `limits`. Lines are read with `config`; a line
    /// longer than its maximum stops a redacted export, because its end could
    /// not be searched.
    ///
    /// # Errors
    ///
    /// Returns a [`RedactionError`] for no rule at all (which would be a raw
    /// export in disguise), more than [`MAX_QUERY_PATTERNS`], a name that
    /// cannot be used, a replacement with a line break, or a pattern that a
    /// search would refuse.
    pub fn new(
        rules: Vec<RedactionRule>,
        limits: &RegexLimits,
        config: SearchConfig,
    ) -> Result<Self, RedactionError> {
        let of_all = |problem| RedactionError {
            rule: None,
            problem,
        };
        if rules.is_empty() {
            return Err(of_all(RedactionProblem::NoRules));
        }
        if rules.len() > MAX_QUERY_PATTERNS {
            let count = rules.len();
            return Err(of_all(RedactionProblem::TooManyRules { count }));
        }
        let matchers = rules.iter().enumerate().map(|(index, rule)| {
            compile(rule, limits).map_err(|problem| RedactionError {
                rule: Some(index),
                problem,
            })
        });
        Ok(Self {
            matchers: matchers.collect::<Result<_, _>>()?,
            rules,
            config,
        })
    }

    /// The rules, in the order their indexes refer to.
    pub fn rules(&self) -> &[RedactionRule] {
        &self.rules
    }

    pub(crate) fn matchers(&self) -> &[Matcher] {
        &self.matchers
    }

    pub(crate) fn config(&self) -> &SearchConfig {
        &self.config
    }
}

fn compile(rule: &RedactionRule, limits: &RegexLimits) -> Result<Matcher, RedactionProblem> {
    if let Some(reason) = name_problem(&rule.name) {
        return Err(RedactionProblem::Name { reason });
    }
    if rule.replacement.contains(['\r', '\n']) {
        return Err(RedactionProblem::ReplacementHasLineBreak);
    }
    rule.pattern
        .compile(limits)
        .map_err(RedactionProblem::Pattern)
}

/// Why redaction rules were refused.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RedactionError {
    /// The index of the rule, or `None` for a problem with all of them.
    pub rule: Option<usize>,
    /// What is wrong.
    pub problem: RedactionProblem,
}

/// What is wrong with redaction rules.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum RedactionProblem {
    /// There is no rule.
    NoRules,
    /// There are more rules than one pass runs.
    TooManyRules {
        /// The number of rules.
        count: usize,
    },
    /// The rule's name cannot be used.
    Name {
        /// Why, and what is acceptable.
        reason: &'static str,
    },
    /// The replacement would change the number of lines.
    ReplacementHasLineBreak,
    /// The pattern is one that a search would refuse as well.
    Pattern(PatternError),
}

impl fmt::Display for RedactionError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Some(index) = self.rule {
            write!(formatter, "redaction rule {}: ", index + 1)?;
        }
        match &self.problem {
            RedactionProblem::NoRules => formatter.write_str(
                "there is no redaction rule: add one, or choose an unredacted export explicitly",
            ),
            RedactionProblem::TooManyRules { count } => write!(
                formatter,
                "there are {count} redaction rules, above the limit of {MAX_QUERY_PATTERNS}: \
                 combine some in a regular expression"
            ),
            RedactionProblem::Name { reason } => formatter.write_str(reason),
            RedactionProblem::ReplacementHasLineBreak => formatter.write_str(
                "the replacement contains a line break, which would change the record's lines: \
                 remove it",
            ),
            RedactionProblem::Pattern(error) => error.fmt(formatter),
        }
    }
}

impl Error for RedactionError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match &self.problem {
            RedactionProblem::Pattern(error) => Some(error),
            RedactionProblem::NoRules
            | RedactionProblem::TooManyRules { .. }
            | RedactionProblem::Name { .. }
            | RedactionProblem::ReplacementHasLineBreak => None,
        }
    }
}
