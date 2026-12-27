use regex::{Regex, RegexBuilder};
use regex_syntax::ast::parse::Parser;

use crate::line_break_check::needs_line_terminator;
use crate::{CaseSensitivity, PatternError, RegexLimits, RegexPattern};

/// Compiles a regular expression within `limits`, with the checks every
/// Logsy pattern gets: not empty, within the size limit, and not asking for
/// a line break.
///
/// Search uses it through [`Matcher::regex`](crate::Matcher::regex); parser
/// profiles use it for their named-capture patterns, which also run on one
/// physical line at a time.
///
/// # Errors
///
/// Returns [`PatternError::Empty`] for an empty pattern,
/// [`PatternError::InvalidRegex`], with the compiler's explanation, for a
/// pattern that does not compile, [`PatternError::RegexTooBig`] for one that
/// would exceed the size limit, and [`PatternError::ContainsLineTerminator`]
/// for one that needs a line break.
pub fn compile_regex(pattern: &RegexPattern, limits: &RegexLimits) -> Result<Regex, PatternError> {
    if pattern.pattern.is_empty() {
        return Err(PatternError::Empty);
    }
    let case_insensitive = pattern.case == CaseSensitivity::Insensitive;
    let regex = RegexBuilder::new(&pattern.pattern)
        .case_insensitive(case_insensitive)
        .size_limit(limits.size_limit())
        .dfa_size_limit(limits.dfa_size_limit())
        .build()
        .map_err(|error| match error {
            regex::Error::CompiledTooBig(limit) => PatternError::RegexTooBig { limit },
            other => PatternError::InvalidRegex {
                message: other.to_string(),
            },
        })?;
    // Parsed again only to inspect what was written: `regex` does not expose
    // its syntax tree. It compiled above, so this parse succeeds; a failure
    // is still reported, not ignored.
    let ast =
        Parser::new()
            .parse(&pattern.pattern)
            .map_err(|error| PatternError::InvalidRegex {
                message: error.to_string(),
            })?;
    if needs_line_terminator(&ast) {
        return Err(PatternError::ContainsLineTerminator);
    }
    Ok(regex)
}
