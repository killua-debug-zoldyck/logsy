//! The table that holds one pattern with its options, which the formats of
//! search profiles and highlight rules share.

use logsy_document::{DocumentErrorKind, DocumentWriter, Section};
use logsy_search::{CaseSensitivity, LiteralPattern, RegexPattern};

use crate::{DefinitionError, PatternSpec};

const LITERAL: &str = "literal";
const REGEX: &str = "regex";
const IGNORE_CASE: &str = "ignore_case";
const WHOLE_WORD: &str = "whole_word";

/// Reads the pattern of `section`, whose other keys may only be `others`. A
/// table without a pattern, or with two, is the problem `not_one`.
pub(crate) fn read_pattern<P: From<DocumentErrorKind>>(
    section: &Section<'_, '_>,
    others: &[&str],
    not_one: P,
) -> Result<PatternSpec, DefinitionError<P>> {
    let allow = |keys: &[&str]| section.reject_unknown_keys(&[keys, others].concat());
    match (section.string(LITERAL)?, section.string(REGEX)?) {
        (Some(text), None) => {
            allow(&[LITERAL, IGNORE_CASE, WHOLE_WORD])?;
            Ok(PatternSpec::Literal(LiteralPattern {
                text: text.value.to_owned(),
                case: case(section)?,
                whole_word: option(section, WHOLE_WORD)?,
            }))
        }
        (None, Some(text)) => {
            // A regular expression says "whole word" with \b.
            allow(&[REGEX, IGNORE_CASE])?;
            Ok(PatternSpec::Regex(RegexPattern {
                pattern: text.value.to_owned(),
                case: case(section)?,
            }))
        }
        (None, None) | (Some(_), Some(_)) => Err(DefinitionError::Invalid {
            location: section.location(),
            problem: not_one,
        }),
    }
}

fn case<P: From<DocumentErrorKind>>(
    section: &Section<'_, '_>,
) -> Result<CaseSensitivity, DefinitionError<P>> {
    Ok(if option(section, IGNORE_CASE)? {
        CaseSensitivity::Insensitive
    } else {
        CaseSensitivity::Sensitive
    })
}

/// An option left out is off.
fn option<P: From<DocumentErrorKind>>(
    section: &Section<'_, '_>,
    key: &str,
) -> Result<bool, DefinitionError<P>> {
    Ok(section.boolean(key)?.is_some_and(|option| option.value))
}

/// Writes `pattern` into the current table, with every option, so the text
/// says what it does.
pub(crate) fn write_pattern(document: &mut DocumentWriter, pattern: &PatternSpec) {
    match pattern {
        PatternSpec::Literal(literal) => {
            document.string(LITERAL, &literal.text);
            document.boolean(IGNORE_CASE, literal.case == CaseSensitivity::Insensitive);
            document.boolean(WHOLE_WORD, literal.whole_word);
        }
        PatternSpec::Regex(regex) => {
            document.string(REGEX, &regex.pattern);
            document.boolean(IGNORE_CASE, regex.case == CaseSensitivity::Insensitive);
        }
    }
}
