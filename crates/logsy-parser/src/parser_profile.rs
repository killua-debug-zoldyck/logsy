use crate::profile_mapping::{map_placing_needs, map_profile, map_profile_name};
use crate::{
    FieldRule, PlacingNeeds, ProfileError, ProfileLimits, RecordBoundary, Severity,
    SeverityExtraction, SeverityRule, TimestampRule,
};

/// The parser profile schema version this Logsy reads, written as
/// `schema_version` at the top of every profile. A profile with another
/// version is rejected rather than guessed at.
pub const PROFILE_SCHEMA_VERSION: u32 = 1;

/// A validated parser profile: how to read one log format (record
/// boundaries, timestamp, severity and named fields), as described in
/// `docs/how-it-works/parser-profiles.html`.
///
/// Profiles are untrusted input. [`parse`](Self::parse) checks every key and
/// value, compiles every pattern within [`ProfileLimits`], and rejects the
/// first problem with a [`ProfileError`] that names the key and its line.
#[derive(Clone, Debug)]
pub struct ParserProfile {
    pub(crate) name: String,
    pub(crate) timestamp: Option<TimestampRule>,
    pub(crate) severity: Option<SeverityRule>,
    pub(crate) fields: Vec<FieldRule>,
    pub(crate) record_boundary: RecordBoundary,
}

impl ParserProfile {
    /// Parses and validates a profile's TOML text.
    ///
    /// # Errors
    ///
    /// Returns a [`ProfileError`] for text above the size limit, invalid
    /// TOML, another schema version, a missing, unknown or mistyped key, an
    /// invalid value, a pattern that does not compile or lacks its named
    /// capture, an invalid timestamp format, or too many fields.
    pub fn parse(text: &str, limits: &ProfileLimits) -> Result<Self, ProfileError> {
        map_profile(text, limits)
    }

    /// The display name in a profile's text, or `None` if it has none that
    /// can be read. Unlike [`parse`](Self::parse) it compiles no pattern, so
    /// a user interface may call it; it says nothing about whether the rest of
    /// the profile is valid.
    pub fn name_of(text: &str, limits: &ProfileLimits) -> Option<String> {
        map_profile_name(text, limits).ok()
    }

    /// What the timestamps of a profile's text need to be placed on the
    /// timeline, or `None` if its `[timestamp]` section cannot be read. Like
    /// [`name_of`](Self::name_of) it compiles no pattern, so a user
    /// interface may call it; it says nothing about the rest of the profile.
    pub fn placing_needs_of(text: &str, limits: &ProfileLimits) -> Option<PlacingNeeds> {
        map_placing_needs(text, limits).ok()
    }

    /// What the profile's timestamps need to be placed on the timeline.
    pub fn placing_needs(&self) -> PlacingNeeds {
        PlacingNeeds::of_rule(self.timestamp.as_ref())
    }

    /// The profile's display name.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// How timestamps are found and read, if the format has them.
    pub fn timestamp(&self) -> Option<&TimestampRule> {
        self.timestamp.as_ref()
    }

    /// How severities are found, if the format has them.
    pub fn severity(&self) -> Option<&SeverityRule> {
        self.severity.as_ref()
    }

    /// The level of an event whose first line is `line`; `None` if the
    /// profile has no severity rule, or the line no level that Logsy knows.
    pub fn severity_of(&self, line: &str) -> Option<Severity> {
        match self.severity.as_ref()?.extract(line) {
            SeverityExtraction::Parsed(level) => Some(level),
            SeverityExtraction::Missing | SeverityExtraction::Unrecognized { .. } => None,
        }
    }

    /// The named fields, in the order the profile defines them.
    pub fn fields(&self) -> &[FieldRule] {
        &self.fields
    }

    /// Where one logical event ends and the next begins.
    pub fn record_boundary(&self) -> RecordBoundary {
        self.record_boundary
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::BuiltinProfile;

    #[test]
    fn the_name_of_a_text_is_found_without_checking_the_rest() {
        let limits = ProfileLimits::default();
        for builtin in BuiltinProfile::ALL {
            let loaded = builtin
                .load(&limits)
                .map(|profile| profile.name().to_owned());
            assert_eq!(ParserProfile::name_of(builtin.text(), &limits), loaded.ok());
        }
        let broken = "schema_version = 1\nname = \"Mine\"\n[severity]\npattern = \"(\"\n";
        assert!(ParserProfile::parse(broken, &limits).is_err());
        assert_eq!(
            ParserProfile::name_of(broken, &limits),
            Some("Mine".to_owned())
        );
        assert_eq!(ParserProfile::name_of("not a profile", &limits), None);
    }
}
