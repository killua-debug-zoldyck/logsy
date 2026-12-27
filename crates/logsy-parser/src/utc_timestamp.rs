use std::fmt;
use std::time::Duration;

/// An instant on the UTC timeline: seconds since 1970-01-01 00:00:00 UTC
/// (negative before it) and nanoseconds within that second.
///
/// Timestamps order chronologically. Leap seconds are not represented, as in
/// Unix time.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct UtcTimestamp {
    seconds: i64,
    nanos: u32,
}

impl UtcTimestamp {
    /// The instant `seconds` after the Unix epoch plus `nanos` nanoseconds,
    /// or `None` if `nanos` is a whole second or more.
    pub const fn from_unix(seconds: i64, nanos: u32) -> Option<Self> {
        if nanos < 1_000_000_000 {
            Some(Self { seconds, nanos })
        } else {
            None
        }
    }

    /// Whole seconds since the Unix epoch, rounded towards the past.
    pub const fn unix_seconds(self) -> i64 {
        self.seconds
    }

    /// Nanoseconds after [`unix_seconds`](Self::unix_seconds).
    pub const fn subsec_nanos(self) -> u32 {
        self.nanos
    }

    /// The time between two instants, whichever is earlier.
    pub fn distance(self, other: Self) -> Duration {
        let (early, late) = (self.min(other), self.max(other));
        // Between two i64 values, so it fits in u64.
        let mut seconds = late.seconds.abs_diff(early.seconds);
        let nanos = match late.nanos.checked_sub(early.nanos) {
            Some(nanos) => nanos,
            // Only if `late` is in a later second.
            None => {
                seconds -= 1;
                late.nanos + 1_000_000_000 - early.nanos
            }
        };
        Duration::new(seconds, nanos)
    }

    /// The instant `duration` earlier, or the earliest representable
    /// instant if that is further back.
    pub fn saturating_sub(self, duration: Duration) -> Self {
        const NANOS_PER_SECOND: i128 = 1_000_000_000;
        let now = i128::from(self.seconds) * NANOS_PER_SECOND + i128::from(self.nanos);
        // A Duration holds at most about 1.8e28 nanoseconds, within i128.
        let back = i128::try_from(duration.as_nanos()).unwrap_or(i128::MAX);
        let earlier = now.saturating_sub(back);
        match i64::try_from(earlier.div_euclid(NANOS_PER_SECOND)) {
            Ok(seconds) => Self {
                seconds,
                // `rem_euclid` is in 0..1e9, so it fits.
                nanos: u32::try_from(earlier.rem_euclid(NANOS_PER_SECOND)).unwrap_or(0),
            },
            Err(_) => Self {
                seconds: i64::MIN,
                nanos: 0,
            },
        }
    }
}

/// ISO 8601 in UTC, such as `2026-03-01T09:15:00.120Z`: to the second, or
/// with 3, 6 or 9 fraction digits where needed. A year outside 0 to 9999 is
/// written with its sign and at least six digits.
impl fmt::Display for UtcTimestamp {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        const SECONDS_PER_DAY: i64 = 86_400;
        let (year, month, day) = civil_from_days(self.seconds.div_euclid(SECONDS_PER_DAY));
        let second = self.seconds.rem_euclid(SECONDS_PER_DAY);
        if (0..=9999).contains(&year) {
            write!(formatter, "{year:04}")?;
        } else {
            write!(formatter, "{year:+07}")?;
        }
        write!(
            formatter,
            "-{month:02}-{day:02}T{:02}:{:02}:{:02}",
            second / 3600,
            second / 60 % 60,
            second % 60
        )?;
        match self.nanos {
            0 => {}
            nanos if nanos % 1_000_000 == 0 => write!(formatter, ".{:03}", nanos / 1_000_000)?,
            nanos if nanos % 1_000 == 0 => write!(formatter, ".{:06}", nanos / 1_000)?,
            nanos => write!(formatter, ".{nanos:09}")?,
        }
        formatter.write_str("Z")
    }
}

/// The proleptic Gregorian date `days` after 1970-01-01: Howard Hinnant's
/// `civil_from_days` algorithm, the inverse of the one
/// [`CivilDateTime::to_utc`](crate::CivilDateTime::to_utc) uses.
fn civil_from_days(days: i64) -> (i64, i64, i64) {
    let days = days + 719_468;
    let era = days.div_euclid(146_097);
    let day_of_era = days.rem_euclid(146_097);
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let shifted_month = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * shifted_month + 2) / 5 + 1;
    let month = if shifted_month < 10 {
        shifted_month + 3
    } else {
        shifted_month - 9
    };
    let year = era * 400 + year_of_era + i64::from(month <= 2);
    (year, month, day)
}

#[cfg(test)]
mod tests {
    use super::UtcTimestamp;
    use crate::{CivilDateTime, UtcOffset};

    fn text(seconds: i64, nanos: u32) -> String {
        UtcTimestamp::from_unix(seconds, nanos)
            .expect("valid")
            .to_string()
    }

    #[test]
    fn instants_are_written_in_iso_8601() {
        assert_eq!(text(0, 0), "1970-01-01T00:00:00Z");
        assert_eq!(text(1_772_356_500, 0), "2026-03-01T09:15:00Z");
        assert_eq!(text(951_782_399, 0), "2000-02-28T23:59:59Z");
        assert_eq!(text(951_782_400, 0), "2000-02-29T00:00:00Z");
        assert_eq!(text(-1, 0), "1969-12-31T23:59:59Z");
    }

    #[test]
    fn a_fraction_has_as_many_digits_as_it_needs() {
        assert_eq!(text(0, 120_000_000), "1970-01-01T00:00:00.120Z");
        assert_eq!(text(0, 1_000), "1970-01-01T00:00:00.000001Z");
        assert_eq!(text(0, 1), "1970-01-01T00:00:00.000000001Z");
    }

    #[test]
    fn years_beyond_four_digits_are_signed_and_never_wrap() {
        assert_eq!(text(253_402_300_800, 0), "+010000-01-01T00:00:00Z");
        assert_eq!(text(-62_167_219_201, 0), "-000001-12-31T23:59:59Z");
        assert!(text(i64::MAX, 0).starts_with('+'));
        assert!(text(i64::MIN, 0).starts_with('-'));
    }

    #[test]
    fn every_day_of_some_years_agrees_with_the_calendar_used_for_reading() {
        for year in [0, 1600, 1900, 1999, 2000, 2024, 2026, 9999] {
            for month in 1..=12 {
                for day in 1..=31 {
                    let Ok(civil) = CivilDateTime::new(Some(year), month, day, 12, 34, 56, 0)
                    else {
                        continue;
                    };
                    let at = civil.to_utc(UtcOffset::UTC).expect("in range");
                    assert_eq!(
                        at.to_string(),
                        format!("{year:04}-{month:02}-{day:02}T12:34:56Z")
                    );
                }
            }
        }
    }
}
