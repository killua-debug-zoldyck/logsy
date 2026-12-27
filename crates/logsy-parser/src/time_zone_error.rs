use std::error::Error;
use std::fmt;

/// A time zone name that cannot be used.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum TimeZoneError {
    /// The name is not an IANA zone in the bundled database nor a fixed
    /// offset.
    UnknownZone {
        /// The name given.
        name: String,
    },
    /// The name looks like a Windows zone name (it contains a space, or is
    /// `UTC` with a signed hour) but is not one of the Windows zones in the
    /// CLDR mapping.
    UnsupportedWindowsZone {
        /// The name given.
        name: String,
    },
}

impl fmt::Display for TimeZoneError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownZone { name } => write!(
                formatter,
                "`{name}` is not a known time zone: use an IANA name such as \
                 \"America/Toronto\" or \"UTC\", or a fixed offset such as \"+05:30\""
            ),
            Self::UnsupportedWindowsZone { name } => write!(
                formatter,
                "`{name}` looks like a Windows time zone name but is not a known one: check \
                 the spelling (for example \"Eastern Standard Time\"), or use the IANA name \
                 instead (for example \"America/New_York\")"
            ),
        }
    }
}

impl Error for TimeZoneError {}
