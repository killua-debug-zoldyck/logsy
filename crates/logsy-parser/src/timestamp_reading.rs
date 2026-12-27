//! Reads captured timestamp text according to a validated format.

use crate::timestamp_format::{Directive, FormatItem};
use crate::{
    CivilDateTime, ParsedTimestamp, TimestampError, TimestampFormat, UtcOffset, UtcTimestamp,
};

const MONTH_NAMES: [&str; 12] = [
    "jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec",
];

/// Most digits `%f` reads: nanosecond precision.
const MAX_FRACTION_DIGITS: usize = 9;

/// Reads `text`, the whole captured timestamp, in `format`.
pub(crate) fn read_timestamp(
    format: &TimestampFormat,
    text: &str,
) -> Result<ParsedTimestamp, TimestampError> {
    let mut cursor = Cursor { text, position: 0 };
    let mut parts = Parts::default();
    for item in format.items() {
        match *item {
            FormatItem::Literal(character) => cursor.literal(character)?,
            FormatItem::Field(directive) => parts.read(directive, &mut cursor)?,
        }
    }
    if cursor.position < text.len() {
        return Err(TimestampError::TrailingText {
            position: cursor.position,
        });
    }
    parts.into_timestamp()
}

/// The components read so far. A validated format guarantees that month,
/// day, hour and minute are read unless the format is Unix seconds.
#[derive(Default)]
struct Parts {
    year: Option<i32>,
    month: u8,
    day: u8,
    hour: u8,
    minute: u8,
    second: u8,
    nanosecond: u32,
    offset: Option<UtcOffset>,
    epoch: Option<i64>,
}

impl Parts {
    fn read(
        &mut self,
        directive: Directive,
        cursor: &mut Cursor<'_>,
    ) -> Result<(), TimestampError> {
        match directive {
            Directive::Year => {
                let year = cursor.fixed_digits(4, "4-digit year")?;
                // Four digits always fit.
                self.year = i32::try_from(year).ok();
            }
            Directive::Month => self.month = cursor.two_digits("2-digit month")?,
            Directive::MonthName => self.month = cursor.month_name()?,
            Directive::Day => self.day = cursor.two_digits("2-digit day")?,
            Directive::DayPadded => self.day = cursor.padded_day()?,
            Directive::Hour => self.hour = cursor.two_digits("2-digit hour")?,
            Directive::Minute => self.minute = cursor.two_digits("2-digit minute")?,
            Directive::Second => self.second = cursor.two_digits("2-digit second")?,
            Directive::Fraction => self.nanosecond = cursor.fraction()?,
            Directive::Offset => self.offset = Some(cursor.offset()?),
            Directive::Epoch => self.epoch = Some(cursor.epoch()?),
        }
        Ok(())
    }

    fn into_timestamp(self) -> Result<ParsedTimestamp, TimestampError> {
        if let Some(seconds) = self.epoch {
            return UtcTimestamp::from_unix(seconds, self.nanosecond)
                .map(ParsedTimestamp::Utc)
                .ok_or(TimestampError::OutOfRange {
                    component: "nanosecond",
                    value: i64::from(self.nanosecond),
                });
        }
        let datetime = CivilDateTime::new(
            self.year,
            self.month,
            self.day,
            self.hour,
            self.minute,
            self.second,
            self.nanosecond,
        )?;
        Ok(
            match self.offset.and_then(|offset| datetime.to_utc(offset)) {
                Some(instant) => ParsedTimestamp::Utc(instant),
                None => ParsedTimestamp::Civil {
                    datetime,
                    offset: self.offset,
                },
            },
        )
    }
}

/// Reads ASCII components from the captured text.
struct Cursor<'t> {
    text: &'t str,
    position: usize,
}

impl Cursor<'_> {
    fn rest(&self) -> &[u8] {
        self.text
            .as_bytes()
            .get(self.position..)
            .unwrap_or_default()
    }

    fn mismatch(&self, expected: &'static str) -> TimestampError {
        TimestampError::Mismatch {
            position: self.position,
            expected,
        }
    }

    fn literal(&mut self, character: char) -> Result<(), TimestampError> {
        let mut encoded = [0; 4];
        let wanted = character.encode_utf8(&mut encoded).as_bytes();
        if self.rest().starts_with(wanted) {
            self.position += wanted.len();
            Ok(())
        } else {
            Err(TimestampError::LiteralMismatch {
                position: self.position,
                expected: character,
            })
        }
    }

    /// Reads up to `max` ASCII digits; returns their value and count.
    fn digits(&self, max: usize) -> (u64, usize) {
        let mut value: u64 = 0;
        let mut count = 0;
        for &byte in self.rest().iter().take(max) {
            if !byte.is_ascii_digit() {
                break;
            }
            // At most 19 digits are read, so this cannot overflow.
            value = value * 10 + u64::from(byte - b'0');
            count += 1;
        }
        (value, count)
    }

    fn fixed_digits(
        &mut self,
        count: usize,
        expected: &'static str,
    ) -> Result<u64, TimestampError> {
        let (value, read) = self.digits(count);
        if read != count {
            return Err(self.mismatch(expected));
        }
        self.position += count;
        Ok(value)
    }

    fn two_digits(&mut self, expected: &'static str) -> Result<u8, TimestampError> {
        // Two digits always fit in a u8.
        self.fixed_digits(2, expected)
            .map(|value| u8::try_from(value).unwrap_or(u8::MAX))
    }

    fn month_name(&mut self) -> Result<u8, TimestampError> {
        let name = self.rest().get(..3).unwrap_or_default();
        let index = MONTH_NAMES
            .iter()
            .position(|month| month.as_bytes().eq_ignore_ascii_case(name))
            .ok_or_else(|| self.mismatch("English month abbreviation"))?;
        self.position += 3;
        // At most 12.
        Ok(u8::try_from(index + 1).unwrap_or(u8::MAX))
    }

    /// `%e`: an optional padding space, then one or two digits.
    fn padded_day(&mut self) -> Result<u8, TimestampError> {
        let start = self.position;
        if self.rest().first() == Some(&b' ') {
            self.position += 1;
        }
        let (value, read) = self.digits(2);
        if read == 0 {
            self.position = start;
            return Err(self.mismatch("day of 1 or 2 digits"));
        }
        self.position += read;
        Ok(u8::try_from(value).unwrap_or(u8::MAX))
    }

    fn fraction(&mut self) -> Result<u32, TimestampError> {
        let (value, read) = self.digits(MAX_FRACTION_DIGITS);
        if read == 0 {
            return Err(self.mismatch("fraction digits"));
        }
        self.position += read;
        // `read` is 1..=9, so the scale is at most 10^8 and the result below
        // 10^9.
        let scale = 10_u64.pow(u32::try_from(MAX_FRACTION_DIGITS - read).unwrap_or(0));
        Ok(u32::try_from(value * scale).unwrap_or(u32::MAX))
    }

    fn offset(&mut self) -> Result<UtcOffset, TimestampError> {
        let sign: i32 = match self.rest().first() {
            Some(b'Z' | b'z') => {
                self.position += 1;
                return Ok(UtcOffset::UTC);
            }
            Some(b'+') => 1,
            Some(b'-') => -1,
            _ => return Err(self.mismatch("UTC offset (Z, +hh:mm, +hhmm or +hh)")),
        };
        self.position += 1;
        let hours = self.fixed_digits(2, "2-digit offset hours")?;
        if self.rest().first() == Some(&b':') {
            self.position += 1;
        }
        let (minutes, read) = self.digits(2);
        match read {
            0 => {}
            2 => self.position += 2,
            _ => return Err(self.mismatch("2-digit offset minutes")),
        }
        if hours > 23 {
            return Err(out_of_range("offset hours", hours));
        }
        if minutes > 59 {
            return Err(out_of_range("offset minutes", minutes));
        }
        // Bounded above: at most 23 * 3600 + 59 * 60.
        let seconds = i32::try_from(hours * 3600 + minutes * 60).unwrap_or(i32::MAX);
        UtcOffset::from_seconds(sign * seconds).ok_or(out_of_range("offset hours", hours))
    }

    fn epoch(&mut self) -> Result<i64, TimestampError> {
        let digits = self
            .rest()
            .iter()
            .take_while(|byte| byte.is_ascii_digit())
            .count();
        if digits == 0 {
            return Err(self.mismatch("Unix seconds"));
        }
        let text = self
            .text
            .get(self.position..self.position + digits)
            .unwrap_or_default();
        self.position += digits;
        text.parse::<i64>().map_err(|_| TimestampError::OutOfRange {
            component: "Unix seconds",
            value: i64::MAX,
        })
    }
}

/// Reads `text` as a whole UTC offset in any form `%z` accepts (`Z`,
/// `+05:30`, `+0530`, `+05`).
pub(crate) fn read_offset(text: &str) -> Option<UtcOffset> {
    let mut cursor = Cursor { text, position: 0 };
    let offset = cursor.offset().ok()?;
    (cursor.position == text.len()).then_some(offset)
}

fn out_of_range(component: &'static str, value: u64) -> TimestampError {
    TimestampError::OutOfRange {
        component,
        value: i64::try_from(value).unwrap_or(i64::MAX),
    }
}
