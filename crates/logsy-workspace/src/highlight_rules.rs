use std::path::Path;

use logsy_document::{DocumentErrorKind, KeyLocation};
use logsy_search::{
    HighlightLimit, Highlighter, MAX_HIGHLIGHT_RULES, Matcher, RegexLimits, SearchError,
};

use crate::document_file::{read_document_file, write_document_file};
use crate::document_name::name_problem;
use crate::highlight_rules_format::{parse_highlight_rules, write_highlight_rules};
use crate::{
    DefinitionError, DocumentKind, HighlightRulesProblem, HighlightStyle, IfPresent, PatternSpec,
    Workspace,
};

/// The highlight rules schema version this Logsy reads and writes.
pub const HIGHLIGHT_RULES_SCHEMA_VERSION: u32 = 1;

/// Largest text of highlight rules, in bytes. As many rules as run on one
/// line fit many times over.
pub const MAX_HIGHLIGHT_RULES_LEN: usize = 64 * 1024;

/// Why highlight rules could not be used or saved.
pub type HighlightRulesError = DefinitionError<HighlightRulesProblem>;

/// The text format's name of the list of rules.
pub(crate) const RULE: &str = "rule";

/// The part of a set of rules that a problem is about.
#[derive(Clone, Copy)]
pub(crate) enum Place {
    Name,
    Rules,
    Pattern { index: usize, key: &'static str },
}

/// One highlight rule: what to find and how it stands out.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HighlightRule {
    /// What to find in a line.
    pub pattern: PatternSpec,
    /// How it stands out.
    pub style: HighlightStyle,
}

/// A named, ordered set of highlight rules. The first rule is the
/// most important one: where two rules match the same text, the earlier wins
/// (see [`Highlighter`]).
///
/// A value of this type is always valid: its patterns were compiled by
/// `logsy-search` within the caller's [`RegexLimits`], which are not part of
/// the rules.
#[derive(Clone, Debug)]
pub struct HighlightRules {
    name: String,
    rules: Vec<HighlightRule>,
    matchers: Vec<Matcher>,
}

impl HighlightRules {
    /// Rules named `name`, the most important first, validated by compiling
    /// them within `limits`.
    ///
    /// # Errors
    ///
    /// Returns [`HighlightRulesError::Invalid`], locating the name or the
    /// rule, for an unusable name, no rule, more than
    /// [`MAX_HIGHLIGHT_RULES`], a pattern that a search would refuse, or a
    /// text above [`MAX_HIGHLIGHT_RULES_LEN`], which could not be read back.
    pub fn new(
        name: &str,
        rules: Vec<HighlightRule>,
        limits: &RegexLimits,
    ) -> Result<Self, HighlightRulesError> {
        Self::checked(name, rules, limits, |place| KeyLocation {
            key: match place {
                Place::Name => "name".to_owned(),
                Place::Rules => RULE.to_owned(),
                Place::Pattern { index, key } => format!("{RULE}[{index}].{key}"),
            },
            at: None,
        })
    }

    /// Validates the parts, locating a problem with `locate`.
    pub(crate) fn checked(
        name: &str,
        rules: Vec<HighlightRule>,
        limits: &RegexLimits,
        locate: impl Fn(Place) -> KeyLocation,
    ) -> Result<Self, HighlightRulesError> {
        let invalid = |place, problem| DefinitionError::Invalid {
            location: locate(place),
            problem,
        };
        if let Some(reason) = name_problem(name) {
            return Err(invalid(Place::Name, HighlightRulesProblem::Name { reason }));
        }
        // Counted before compiling, which is the expensive part.
        let count = rules.len();
        if count == 0 {
            return Err(invalid(Place::Rules, HighlightRulesProblem::NoRules));
        }
        if count > MAX_HIGHLIGHT_RULES {
            let problem = HighlightRulesProblem::TooManyRules { count };
            return Err(invalid(Place::Rules, problem));
        }
        let matchers = rules.iter().enumerate().map(|(index, rule)| {
            let key = rule.pattern.key();
            rule.pattern.compile(limits).map_err(|error| {
                invalid(
                    Place::Pattern { index, key },
                    HighlightRulesProblem::Pattern(error),
                )
            })
        });
        let checked = Self {
            matchers: matchers.collect::<Result<_, _>>()?,
            name: name.to_owned(),
            rules,
        };
        // What is saved or exported must be readable again.
        let len = checked.to_text().len();
        if len > MAX_HIGHLIGHT_RULES_LEN {
            let max = MAX_HIGHLIGHT_RULES_LEN;
            let problem = DocumentErrorKind::TooLarge { len, max }.into();
            return Err(invalid(Place::Rules, problem));
        }
        Ok(checked)
    }

    /// Reads a text of rules, validating it as [`new`](Self::new) does.
    ///
    /// # Errors
    ///
    /// Returns [`HighlightRulesError::Invalid`], with the key and line, for a
    /// text above [`MAX_HIGHLIGHT_RULES_LEN`], invalid TOML, another schema
    /// version, an unknown key or style, and the errors of
    /// [`new`](Self::new).
    pub fn parse(text: &str, limits: &RegexLimits) -> Result<Self, HighlightRulesError> {
        parse_highlight_rules(text, limits)
    }

    /// The rules' text, with every option written out.
    /// [`parse`](Self::parse) reads it back to equal rules.
    pub fn to_text(&self) -> String {
        write_highlight_rules(self)
    }

    /// The name of the set.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The rules, the most important first. `HighlightSpan::rule` is an index
    /// into them.
    pub fn rules(&self) -> &[HighlightRule] {
        &self.rules
    }

    /// What finds these rules' matches in a line.
    ///
    /// # Errors
    ///
    /// As for [`Highlighter::new`]; a valid set is never refused.
    pub fn highlighter(&self, limit: HighlightLimit) -> Result<Highlighter, SearchError> {
        Highlighter::new(self.matchers.clone(), limit)
    }
}

/// Reads and validates the highlight rules file at `path`.
///
/// # Errors
///
/// Returns [`HighlightRulesError::File`] if the file cannot be read or is not
/// UTF-8 text, and the errors of [`HighlightRules::parse`].
pub fn import_highlight_rules(
    path: &Path,
    limits: &RegexLimits,
) -> Result<HighlightRules, HighlightRulesError> {
    HighlightRules::parse(&read_document_file(path, MAX_HIGHLIGHT_RULES_LEN)?, limits)
}

/// Writes `rules` to a new file at `path`.
///
/// # Errors
///
/// Returns [`HighlightRulesError::File`] if anything is at `path` (an export
/// never overwrites) or the file cannot be written.
pub fn export_highlight_rules(
    path: &Path,
    rules: &HighlightRules,
) -> Result<(), HighlightRulesError> {
    Ok(write_document_file(path, &rules.to_text())?)
}

/// Saved highlight rules.
impl Workspace {
    /// Saves `rules` under their name.
    ///
    /// # Errors
    ///
    /// Returns [`HighlightRulesError::Workspace`] with the errors of
    /// [`save_document`](Self::save_document).
    pub fn save_highlight_rules(
        &mut self,
        rules: &HighlightRules,
        if_present: IfPresent,
    ) -> Result<(), HighlightRulesError> {
        Ok(self.save_document(
            DocumentKind::HighlightRules,
            rules.name(),
            &rules.to_text(),
            if_present,
        )?)
    }

    /// The saved highlight rules named `name`, validated again within
    /// `limits`, or `None` if there are none.
    ///
    /// # Errors
    ///
    /// Returns the errors of [`document`](Self::document) and
    /// [`HighlightRules::parse`].
    pub fn highlight_rules(
        &self,
        name: &str,
        limits: &RegexLimits,
    ) -> Result<Option<HighlightRules>, HighlightRulesError> {
        self.document(DocumentKind::HighlightRules, name)?
            .map(|text| HighlightRules::parse(&text, limits))
            .transpose()
    }
}
