use std::ops::Range;

use logsy_search::{CaseSensitivity, RegexLimits, RegexPattern, compile_regex};
use regex::Regex;

use crate::CaptureError;

/// A profile pattern: a regular expression with a named capture group whose
/// text is the value to extract.
///
/// Patterns run on one physical line at a time, so like search patterns they
/// may not ask for a line break, and they compile within validated
/// [`RegexLimits`]. Matching is case-sensitive unless the pattern says
/// otherwise with `(?i)`.
#[derive(Clone, Debug)]
pub struct CapturePattern {
    regex: Regex,
    group: String,
}

impl CapturePattern {
    /// Compiles `pattern`, which must contain the capture group `group`,
    /// with the same checks as search patterns.
    ///
    /// # Errors
    ///
    /// Returns [`CaptureError::Pattern`] for a pattern that is empty, does
    /// not compile, exceeds `limits` or needs a line break, and
    /// [`CaptureError::MissingCapture`] if it has no group named `group`.
    pub fn new(pattern: &str, group: &str, limits: &RegexLimits) -> Result<Self, CaptureError> {
        let regex = compile_regex(
            &RegexPattern {
                pattern: pattern.to_owned(),
                case: CaseSensitivity::Sensitive,
            },
            limits,
        )
        .map_err(CaptureError::Pattern)?;
        if !regex.capture_names().flatten().any(|name| name == group) {
            return Err(CaptureError::MissingCapture {
                group: group.to_owned(),
            });
        }
        Ok(Self {
            regex,
            group: group.to_owned(),
        })
    }

    /// The pattern as written.
    pub fn as_str(&self) -> &str {
        self.regex.as_str()
    }

    /// The name of the capture group that holds the value.
    pub fn group(&self) -> &str {
        &self.group
    }

    /// The byte range in `text` of the group in the pattern's first match,
    /// or `None` if the pattern does not match or its first match does not
    /// take part in the group.
    pub fn capture(&self, text: &str) -> Option<Range<usize>> {
        self.regex
            .captures(text)
            .and_then(|found| found.name(&self.group))
            .map(|group| group.range())
    }
}
