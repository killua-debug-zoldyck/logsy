use std::error::Error;
use std::fmt;

use logsy_document::{DocumentError, DocumentErrorKind, KeyLocation, TextLocation};
use logsy_search::PatternError;

use crate::{FormatError, TimeZoneError};

/// Why a parser profile was rejected: what is wrong, at which key and where
/// in the text, so the author can fix it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProfileError {
    location: KeyLocation,
    kind: ProfileErrorKind,
}

impl ProfileError {
    pub(crate) fn new(location: KeyLocation, kind: ProfileErrorKind) -> Self {
        Self { location, kind }
    }

    /// The dotted path of the offending key, such as `fields[2].pattern`, or
    /// an empty string for an error about the whole document.
    pub fn key(&self) -> &str {
        &self.location.key
    }

    /// Where in the profile text the problem is, when known.
    pub fn location(&self) -> Option<TextLocation> {
        self.location.at
    }

    /// What is wrong.
    pub fn kind(&self) -> &ProfileErrorKind {
        &self.kind
    }
}

impl fmt::Display for ProfileError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}{}", self.location, self.kind)
    }
}

impl Error for ProfileError {}

/// The problems every Logsy document can have, in a profile's terms.
impl From<DocumentError> for ProfileError {
    fn from(error: DocumentError) -> Self {
        let kind = match error.kind {
            DocumentErrorKind::TooLarge { len, max } => ProfileErrorKind::TooLarge { len, max },
            DocumentErrorKind::Syntax { message } => ProfileErrorKind::Syntax { message },
            DocumentErrorKind::UnsupportedSchemaVersion { found, supported } => {
                ProfileErrorKind::UnsupportedSchemaVersion { found, supported }
            }
            DocumentErrorKind::MissingKey => ProfileErrorKind::MissingKey,
            DocumentErrorKind::WrongType { expected, found } => {
                ProfileErrorKind::WrongType { expected, found }
            }
            DocumentErrorKind::UnknownKey { allowed } => ProfileErrorKind::UnknownKey { allowed },
            DocumentErrorKind::IntegerOverflow => ProfileErrorKind::InvalidValue {
                reason: "the integer does not fit in 64 bits",
            },
        };
        Self::new(error.location, kind)
    }
}

/// What is wrong with a parser profile.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum ProfileErrorKind {
    /// The text is larger than the profile size limit.
    TooLarge {
        /// The text's length, in bytes.
        len: usize,
        /// The limit, in bytes.
        max: usize,
    },
    /// The text is not valid TOML.
    Syntax {
        /// The TOML parser's explanation.
        message: String,
    },
    /// The profile is written for a schema version this Logsy does not read.
    UnsupportedSchemaVersion {
        /// The version in the profile.
        found: i64,
        /// The version this Logsy reads.
        supported: u32,
    },
    /// A required key is missing.
    MissingKey,
    /// A value has the wrong TOML type.
    WrongType {
        /// The type expected.
        expected: &'static str,
        /// The type found.
        found: &'static str,
    },
    /// A key is not part of the schema here, often a typo.
    UnknownKey {
        /// The keys allowed in this table, comma-separated.
        allowed: String,
    },
    /// A value is not acceptable.
    InvalidValue {
        /// Why, and what is acceptable.
        reason: &'static str,
    },
    /// A value is not one of a fixed set of choices.
    UnknownChoice {
        /// The value given.
        value: String,
        /// The choices, comma-separated.
        allowed: String,
    },
    /// A pattern does not compile within the limits.
    Pattern(PatternError),
    /// A pattern lacks the named capture group holding the value.
    MissingCapture {
        /// The group name required.
        group: String,
    },
    /// The timestamp format is not valid.
    Format(FormatError),
    /// The time zone does not resolve.
    TimeZone(TimeZoneError),
    /// A unit is given for a text field.
    UnitOnText,
    /// A field name is not a valid identifier.
    InvalidFieldName {
        /// The name given.
        name: String,
    },
    /// A field name is reserved for the profile's own sections.
    ReservedFieldName {
        /// The name given.
        name: String,
    },
    /// Two fields have the same name.
    DuplicateField {
        /// The repeated name.
        name: String,
    },
    /// The profile defines more fields than the limit.
    TooManyFields {
        /// The number defined.
        count: usize,
        /// The limit.
        max: usize,
    },
    /// The `timestamp_boundary` strategy is chosen without a `[timestamp]`
    /// section.
    BoundaryNeedsTimestamp,
}

impl Error for ProfileErrorKind {}

impl fmt::Display for ProfileErrorKind {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooLarge { len, max } => write!(
                formatter,
                "the profile is {len} bytes, above the {max}-byte limit: shorten it or raise \
                 the profile size limit"
            ),
            Self::Syntax { message } => {
                write!(
                    formatter,
                    "the profile is not valid TOML: {}",
                    message.trim_end()
                )
            }
            Self::UnsupportedSchemaVersion { found, supported } => {
                if *found > i64::from(*supported) {
                    write!(
                        formatter,
                        "the profile uses schema version {found}, which is newer than this \
                         version of Logsy reads ({supported}): update Logsy, or rewrite the \
                         profile for schema version {supported}"
                    )
                } else {
                    write!(
                        formatter,
                        "schema version {found} does not exist: use schema_version = {supported}"
                    )
                }
            }
            Self::MissingKey => formatter.write_str("this required key is missing"),
            Self::WrongType { expected, found } => {
                write!(formatter, "expected {expected}, found {found}")
            }
            Self::UnknownKey { allowed } => {
                write!(
                    formatter,
                    "unknown key; the keys allowed here are: {allowed}"
                )
            }
            Self::InvalidValue { reason } => formatter.write_str(reason),
            Self::UnknownChoice { value, allowed } => {
                write!(formatter, "`{value}` is not one of: {allowed}")
            }
            Self::Pattern(error) => fmt::Display::fmt(error, formatter),
            Self::MissingCapture { group } => write!(
                formatter,
                "the pattern has no capture group named `{group}`: wrap the text to extract in \
                 (?<{group}>...)"
            ),
            Self::Format(error) => fmt::Display::fmt(error, formatter),
            Self::TimeZone(error) => fmt::Display::fmt(error, formatter),
            Self::UnitOnText => formatter.write_str(
                "a unit applies only to numbers: set `type` to \"integer\" or \"float\", or \
                 remove `unit`",
            ),
            Self::InvalidFieldName { name } => write!(
                formatter,
                "`{name}` is not a valid field name: start with a lowercase letter and use only \
                 lowercase letters, digits and underscores, at most 64 characters"
            ),
            Self::ReservedFieldName { name } => write!(
                formatter,
                "`{name}` is reserved for the profile's [{name}] section: choose another field \
                 name"
            ),
            Self::DuplicateField { name } => write!(
                formatter,
                "a field named `{name}` is already defined: field names must be unique"
            ),
            Self::TooManyFields { count, max } => write!(
                formatter,
                "the profile defines {count} fields, above the limit of {max}: remove fields"
            ),
            Self::BoundaryNeedsTimestamp => formatter.write_str(
                "the timestamp_boundary strategy starts a record at each line with a timestamp, \
                 so the profile needs a [timestamp] section",
            ),
        }
    }
}
