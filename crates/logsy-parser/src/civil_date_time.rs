use crate::{TimestampError, UtcOffset, UtcTimestamp};

const SECONDS_PER_DAY: i64 = 86_400;

/// A calendar date and time of day as written in a log, without a time zone:
/// it names an instant only together with an offset or a zone.
///
/// The year is optional because some formats (syslog) leave it out; it is
/// then inferred when timestamps are normalized. Every value is validated:
/// the day exists in its month (29 February only in leap years, or in any
/// year when the year is unknown), hours are 0 to 23 and minutes and seconds
/// 0 to 59.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct CivilDateTime {
    year: Option<i32>,
    month: u8,
    day: u8,
    hour: u8,
    minute: u8,
    second: u8,
    nanosecond: u32,
}

impl CivilDateTime {
    /// A validated date and time. Years run from 0 to 9999.
    ///
    /// # Errors
    ///
    /// Returns [`TimestampError::OutOfRange`] for a component outside its
    /// range and [`TimestampError::ImpossibleDate`] for a day its month does
    /// not have.
    pub fn new(
        year: Option<i32>,
        month: u8,
        day: u8,
        hour: u8,
        minute: u8,
        second: u8,
        nanosecond: u32,
    ) -> Result<Self, TimestampError> {
        if let Some(year) = year {
            check("year", i64::from(year), 0, 9999)?;
        }
        check("month", i64::from(month), 1, 12)?;
        if day == 0 || day > days_in_month(year, month) {
            return Err(TimestampError::ImpossibleDate { year, month, day });
        }
        check("hour", i64::from(hour), 0, 23)?;
        check("minute", i64::from(minute), 0, 59)?;
        check("second", i64::from(second), 0, 59)?;
        check("nanosecond", i64::from(nanosecond), 0, 999_999_999)?;
        Ok(Self {
            year,
            month,
            day,
            hour,
            minute,
            second,
            nanosecond,
        })
    }

    /// The year, if the timestamp carried one.
    pub const fn year(self) -> Option<i32> {
        self.year
    }

    /// The month, 1 to 12.
    pub const fn month(self) -> u8 {
        self.month
    }

    /// The day of the month, from 1.
    pub const fn day(self) -> u8 {
        self.day
    }

    /// The hour, 0 to 23.
    pub const fn hour(self) -> u8 {
        self.hour
    }

    /// The minute, 0 to 59.
    pub const fn minute(self) -> u8 {
        self.minute
    }

    /// The second, 0 to 59.
    pub const fn second(self) -> u8 {
        self.second
    }

    /// Nanoseconds within the second.
    pub const fn nanosecond(self) -> u32 {
        self.nanosecond
    }

    /// The instant this date and time names at `offset` from UTC, or `None`
    /// if the year is unknown.
    pub fn to_utc(self, offset: UtcOffset) -> Option<UtcTimestamp> {
        let year = self.year?;
        let days = days_from_civil(i64::from(year), self.month, self.day);
        let local = days * SECONDS_PER_DAY
            + i64::from(self.hour) * 3600
            + i64::from(self.minute) * 60
            + i64::from(self.second);
        // Cannot overflow: years are 0..=9999, so `local` is within ±4e11.
        UtcTimestamp::from_unix(local - i64::from(offset.seconds()), self.nanosecond)
    }
}

fn check(component: &'static str, value: i64, min: i64, max: i64) -> Result<(), TimestampError> {
    if (min..=max).contains(&value) {
        Ok(())
    } else {
        Err(TimestampError::OutOfRange { component, value })
    }
}

fn is_leap(year: i32) -> bool {
    year % 4 == 0 && (year % 100 != 0 || year % 400 == 0)
}

/// Days in `month` of `year`; February has 29 when the year is unknown.
fn days_in_month(year: Option<i32>, month: u8) -> u8 {
    match month {
        2 if year.is_none_or(is_leap) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

/// Days from 1970-01-01 to the given proleptic Gregorian date: Howard
/// Hinnant's `days_from_civil` algorithm.
fn days_from_civil(year: i64, month: u8, day: u8) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let year_of_era = year - era * 400;
    let month = i64::from(month);
    let shifted_month = if month > 2 { month - 3 } else { month + 9 };
    let day_of_year = (153 * shifted_month + 2) / 5 + i64::from(day) - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    era * 146_097 + day_of_era - 719_468
}
