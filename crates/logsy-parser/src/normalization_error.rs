use std::error::Error;
use std::fmt;

/// Why a timestamp could not be placed on the UTC timeline. These are
/// flags for the view, not failures: the event is kept.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum NormalizationError {
    /// The timestamp has no offset and the source has no time zone.
    NoTimeZone,
    /// The timestamp has no year and no reference year was given.
    NoReferenceYear,
    /// The inferred year has no such day (29 February outside a leap year).
    NoSuchDate {
        /// The inferred year.
        year: i32,
        /// The month.
        month: u8,
        /// The day.
        day: u8,
    },
    /// The local time is outside the time zone database's range.
    OutOfRange,
}

impl fmt::Display for NormalizationError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoTimeZone => formatter.write_str(
                "the timestamp has no UTC offset and the source has no time zone: set \
                 `timezone` in the profile's [timestamp] section",
            ),
            Self::NoReferenceYear => formatter.write_str(
                "the timestamp has no year and no reference year is known for the source",
            ),
            Self::NoSuchDate { year, month, day } => write!(
                formatter,
                "the inferred date {year:04}-{month:02}-{day:02} does not exist"
            ),
            Self::OutOfRange => {
                formatter.write_str("the timestamp is outside the time zone database's range")
            }
        }
    }
}

impl Error for NormalizationError {}
