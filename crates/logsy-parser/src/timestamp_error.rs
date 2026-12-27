use std::error::Error;
use std::fmt;

/// Why a captured timestamp could not be read. Positions are byte offsets
/// within the captured text.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum TimestampError {
    /// The text does not have the shape a directive expects.
    Mismatch {
        /// Where the directive starts.
        position: usize,
        /// What the directive expects, such as `2-digit month`.
        expected: &'static str,
    },
    /// A character the format requires is not there.
    LiteralMismatch {
        /// Where the character should be.
        position: usize,
        /// The character the format requires.
        expected: char,
    },
    /// Text is left over after the whole format was read.
    TrailingText {
        /// Where the leftover text starts.
        position: usize,
    },
    /// A component is outside its range, such as month 13.
    OutOfRange {
        /// Which component.
        component: &'static str,
        /// Its value; saturated for numbers too large to hold.
        value: i64,
    },
    /// The day does not exist in its month, such as 30 February.
    ImpossibleDate {
        /// The year, if the timestamp has one.
        year: Option<i32>,
        /// The month.
        month: u8,
        /// The day.
        day: u8,
    },
}

impl fmt::Display for TimestampError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Mismatch { position, expected } => write!(
                formatter,
                "the timestamp does not match the profile's format at position {}: expected {expected}",
                position + 1
            ),
            Self::LiteralMismatch { position, expected } => write!(
                formatter,
                "the timestamp does not match the profile's format at position {}: expected `{expected}`",
                position + 1
            ),
            Self::TrailingText { position } => write!(
                formatter,
                "the timestamp has text after position {position} that the profile's format does \
                 not describe"
            ),
            Self::OutOfRange { component, value } => {
                write!(
                    formatter,
                    "the timestamp's {component} {value} is out of range"
                )
            }
            Self::ImpossibleDate { year, month, day } => match year {
                Some(year) => write!(
                    formatter,
                    "{year:04}-{month:02}-{day:02} is not a date: the month has no such day"
                ),
                None => write!(
                    formatter,
                    "--{month:02}-{day:02} is not a date in any year: the month has no such day"
                ),
            },
        }
    }
}

impl Error for TimestampError {}
