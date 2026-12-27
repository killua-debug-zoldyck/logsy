use crate::{CapturePattern, SourceTimeZone, TimestampFormat};

/// How a profile finds and reads the timestamp of an event: a pattern whose
/// `timestamp` capture holds the text, the format that text is written in,
/// and the source's time zone for timestamps written without an offset.
#[derive(Clone, Debug)]
pub struct TimestampRule {
    pub(crate) pattern: CapturePattern,
    pub(crate) format: TimestampFormat,
    pub(crate) zone: Option<SourceTimeZone>,
}

impl TimestampRule {
    /// The pattern; its capture group is named `timestamp`.
    pub fn pattern(&self) -> &CapturePattern {
        &self.pattern
    }

    /// The format of the captured text.
    pub fn format(&self) -> &TimestampFormat {
        &self.format
    }

    /// The source's time zone name as written in the profile, if given.
    pub fn timezone(&self) -> Option<&str> {
        self.zone.as_ref().map(SourceTimeZone::name)
    }

    /// The source's time zone, resolved when the profile was loaded, for
    /// timestamps written without an offset.
    pub fn zone(&self) -> Option<&SourceTimeZone> {
        self.zone.as_ref()
    }
}
