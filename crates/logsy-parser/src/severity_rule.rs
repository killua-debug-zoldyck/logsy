use crate::CapturePattern;

/// How a profile finds the severity of an event: a pattern whose `severity`
/// capture holds the level's text, such as `WARN`.
#[derive(Clone, Debug)]
pub struct SeverityRule {
    pub(crate) pattern: CapturePattern,
}

impl SeverityRule {
    /// The pattern; its capture group is named `severity`.
    pub fn pattern(&self) -> &CapturePattern {
        &self.pattern
    }
}
