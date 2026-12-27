//! A time range as the user types it: two instants in UTC, for the
//! timeline's time filter and a chart's range.

use std::error::Error;
use std::fmt;

use logsy_parser::{CivilDateTime, TimeRange, UtcOffset, UtcTimestamp};

/// What is wrong with a typed time range.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TimeInputError {
    /// This text is no date and time.
    NotATime {
        /// The text.
        text: String,
    },
    /// The range does not start before it ends.
    Empty,
}

impl fmt::Display for TimeInputError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotATime { text } => write!(
                formatter,
                "\"{text}\" is not a time: write it as YYYY-MM-DD HH:MM, with seconds if wanted, \
                 in UTC"
            ),
            Self::Empty => formatter.write_str("the range must start before it ends"),
        }
    }
}

impl Error for TimeInputError {}

/// The range from `from` up to, but not including, `to`, each written as
/// `YYYY-MM-DD HH:MM[:SS[.fff]]` in UTC. An empty side is open; `None` if
/// both are.
///
/// # Errors
///
/// Returns a [`TimeInputError`].
pub fn parse_time_range(from: &str, to: &str) -> Result<Option<TimeRange>, TimeInputError> {
    let (from, to) = (side(from)?, side(to)?);
    if from.is_none() && to.is_none() {
        return Ok(None);
    }
    // No log has a time near either end of what a timestamp holds.
    let start = from.or_else(|| UtcTimestamp::from_unix(i64::MIN, 0));
    let end = to.or_else(|| UtcTimestamp::from_unix(i64::MAX, 0));
    let range = start.zip(end);
    let range = range.and_then(|(start, end)| TimeRange::new(start, end).ok());
    range.map(Some).ok_or(TimeInputError::Empty)
}

/// The two texts that [`parse_time_range`] reads `range` from.
pub(crate) fn time_range_input(range: TimeRange) -> (String, String) {
    let written = |at: UtcTimestamp, open: i64| {
        // An open side is the smallest or the largest instant.
        if Some(at) == UtcTimestamp::from_unix(open, 0) {
            String::new()
        } else {
            at.to_string().replace('T', " ").replace('Z', "")
        }
    };
    (
        written(range.start(), i64::MIN),
        written(range.end(), i64::MAX),
    )
}

/// One side of a range; `None` if it is left empty.
fn side(text: &str) -> Result<Option<UtcTimestamp>, TimeInputError> {
    let text = text.trim();
    if text.is_empty() {
        return Ok(None);
    }
    instant(text)
        .map(Some)
        .ok_or_else(|| TimeInputError::NotATime {
            text: text.to_owned(),
        })
}

fn instant(text: &str) -> Option<UtcTimestamp> {
    let (date, time) = text.split_once(' ')?;
    let [year, month, day] = split(date, '-')?;
    let (time, fraction) = match time.split_once('.') {
        Some((time, fraction)) => (time, Some(fraction)),
        None => (time, None),
    };
    let ([hour, minute], second) = match split::<3>(time, ':') {
        Some([hour, minute, second]) => ([hour, minute], Some(second)),
        None => (split(time, ':')?, None),
    };
    let nanos = match fraction {
        None => 0,
        // Only of a second that is written.
        Some(fraction) if second.is_some() && (1..=9).contains(&fraction.len()) => {
            number(fraction, fraction.len())? * 10_u32.pow(9 - fraction.len() as u32)
        }
        Some(_) => return None,
    };
    let two = |text| u8::try_from(number(text, 2)?).ok();
    let second = match second {
        Some(second) => two(second)?,
        None => 0,
    };
    let year = i32::try_from(number(year, 4)?).ok()?;
    let civil = CivilDateTime::new(
        Some(year),
        two(month)?,
        two(day)?,
        two(hour)?,
        two(minute)?,
        second,
        nanos,
    );
    civil.ok()?.to_utc(UtcOffset::UTC)
}

/// The parts of `text`, if there are exactly `N`.
fn split<const N: usize>(text: &str, by: char) -> Option<[&str; N]> {
    text.split(by).collect::<Vec<_>>().try_into().ok()
}

/// The number that `text` writes with exactly `width` digits.
fn number(text: &str, width: usize) -> Option<u32> {
    let digits = text.len() == width && text.bytes().all(|byte| byte.is_ascii_digit());
    digits.then(|| text.parse().ok())?
}

#[cfg(test)]
mod tests {
    use logsy_parser::UtcTimestamp;

    use super::*;

    fn range(from: &str, to: &str) -> (String, String) {
        match parse_time_range(from, to) {
            Ok(Some(range)) => (range.start().to_string(), range.end().to_string()),
            other => panic!("{from:?} {to:?}: {other:?}"),
        }
    }

    #[test]
    fn both_sides_are_read_in_utc_with_seconds_and_fraction_if_written() {
        assert_eq!(
            range("2026-03-01 09:15", " 2026-03-01 09:15:07.25 "),
            (
                "2026-03-01T09:15:00Z".to_owned(),
                "2026-03-01T09:15:07.250Z".to_owned()
            )
        );
    }

    #[test]
    fn an_empty_side_is_open() {
        let at = "2026-03-01 09:15";
        let instant = |text: &str| {
            parse_time_range(text, "")
                .ok()
                .flatten()
                .map(TimeRange::start)
        };
        let from = instant(at).unwrap_or_else(|| panic!("no range"));
        let open_start = parse_time_range("  ", at).ok().flatten();
        let open_start = open_start.unwrap_or_else(|| panic!("no range"));
        assert_eq!(open_start.end(), from);
        assert!(open_start.contains(UtcTimestamp::from_unix(-100_000_000_000, 0).unwrap_or(from)));
        let open_end = parse_time_range(at, "").ok().flatten();
        let later = UtcTimestamp::from_unix(1_000_000_000_000, 0).unwrap_or(from);
        assert!(open_end.is_some_and(|range| range.contains(later)));
        assert_eq!(parse_time_range("", ""), Ok(None));
    }

    #[test]
    fn a_range_is_written_as_it_is_read() {
        for (from, to) in [
            ("2026-03-01 09:15:00", "2026-03-01 09:15:07.250"),
            ("", "2026-03-01 09:15:00"),
            ("2026-03-01 09:15:00", ""),
        ] {
            let range = parse_time_range(from, to).ok().flatten();
            let range = range.unwrap_or_else(|| panic!("no range"));
            assert_eq!(time_range_input(range), (from.to_owned(), to.to_owned()));
        }
    }

    #[test]
    fn what_is_no_time_is_refused_with_the_text() {
        for wrong in [
            "yesterday",
            "2026-03-01",
            "2026-02-30 10:00",
            "2026-03-01 24:00",
            "2026-3-1 10:00",
            "2026-03-01 10:00:00.",
            "2026-03-01 10:00:00.1234567890",
            "2026-03-01 10:00 +01:00",
            "２026-03-01 10:00",
            "+026-03-01 10:00",
        ] {
            let refused = Err(TimeInputError::NotATime {
                text: wrong.to_owned(),
            });
            assert_eq!(parse_time_range(wrong, ""), refused, "{wrong}");
            assert_eq!(parse_time_range("", wrong), refused, "{wrong}");
        }
    }

    #[test]
    fn a_range_that_is_empty_or_reversed_is_refused() {
        for (from, to) in [
            ("2026-03-01 10:00", "2026-03-01 10:00"),
            ("2026-03-02 10:00", "2026-03-01 10:00"),
        ] {
            assert_eq!(parse_time_range(from, to), Err(TimeInputError::Empty));
        }
    }
}
