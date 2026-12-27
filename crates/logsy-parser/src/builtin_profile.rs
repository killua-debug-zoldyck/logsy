use crate::{ParserProfile, ProfileError, ProfileLimits};

/// A parser profile that ships with Logsy for a common log format.
///
/// Each one is ordinary schema-version-1 profile text, embedded in the
/// binary (no file is read at run time) and validated by
/// [`ParserProfile::parse`] like any user profile. The variants each
/// profile reads, and its limitations, are documented in
/// `docs/how-it-works/parser-profiles.html` and in comments at the top of its text.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BuiltinProfile {
    /// `2026-03-01 09:15:00.123 INFO message` or `[INFO]`, stack traces
    /// attached.
    GenericText,
    /// `2026-03-01 09:15:00.123Z INFO message` or `[INFO]`, in UTC, stack
    /// traces attached. The format language has no optional parts, so the
    /// `Z` needs a profile of its own.
    GenericTextUtc,
    /// `2026-03-01T09:15:00.123+01:00 INFO message`, stack traces attached.
    GenericIso8601,
    /// JSON Lines with common timestamp, level and message keys, including
    /// Serilog's compact JSON (`@t`, `@l`, `@mt`).
    JsonLines,
    /// Serilog's text file sink with its default output template.
    SerilogText,
    /// Log4j / Logback `%d %-5p [%t] %c - %m%n`.
    Log4j,
    /// IIS W3C extended log with IIS's default fields, in UTC.
    IisW3c,
    /// Nginx access log in the `combined` format.
    NginxAccess,
    /// Nginx error log.
    NginxError,
}

impl BuiltinProfile {
    /// Every built-in profile, in the order a profile picker lists them.
    pub const ALL: [Self; 9] = [
        Self::GenericText,
        Self::GenericTextUtc,
        Self::GenericIso8601,
        Self::JsonLines,
        Self::SerilogText,
        Self::Log4j,
        Self::IisW3c,
        Self::NginxAccess,
        Self::NginxError,
    ];

    /// The profile's TOML text, for example to copy it into a user profile
    /// and add a time zone.
    pub fn text(self) -> &'static str {
        match self {
            Self::GenericText => include_str!("../profiles/generic-text.toml"),
            Self::GenericTextUtc => include_str!("../profiles/generic-text-utc.toml"),
            Self::GenericIso8601 => include_str!("../profiles/generic-iso8601.toml"),
            Self::JsonLines => include_str!("../profiles/json-lines.toml"),
            Self::SerilogText => include_str!("../profiles/serilog-text.toml"),
            Self::Log4j => include_str!("../profiles/log4j.toml"),
            Self::IisW3c => include_str!("../profiles/iis-w3c.toml"),
            Self::NginxAccess => include_str!("../profiles/nginx-access.toml"),
            Self::NginxError => include_str!("../profiles/nginx-error.toml"),
        }
    }

    /// Parses and validates the profile within `limits`, as
    /// [`ParserProfile::parse`] does for any profile.
    ///
    /// # Errors
    ///
    /// Returns a [`ProfileError`] only if `limits` are tighter than the
    /// profile needs (its text length, field count or regex sizes); the
    /// built-in texts are valid under [`ProfileLimits::default`], which the
    /// tests check.
    pub fn load(self, limits: &ProfileLimits) -> Result<ParserProfile, ProfileError> {
        ParserProfile::parse(self.text(), limits)
    }
}
