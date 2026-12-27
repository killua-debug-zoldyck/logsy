//! Shared helpers: building timestamps and zones.

use std::fmt::Display;

use logsy_parser::{CivilDateTime, ParsedTimestamp, SourceTimeZone, UtcOffset, UtcTimestamp};

/// Unwraps a setup step, naming it in the panic. Helpers are not `#[test]`
/// functions, so Clippy's test exemption for `unwrap` does not cover them.
pub fn must<T, E: Display>(result: Result<T, E>, step: &str) -> T {
    result.unwrap_or_else(|error| panic!("{step}: {error}"))
}

/// A zone that must resolve.
pub fn zone(name: &str) -> SourceTimeZone {
    must(SourceTimeZone::from_name(name), "resolve zone")
}

/// A civil timestamp without offset.
pub fn naive(year: Option<i32>, date: (u8, u8), time: (u8, u8, u8)) -> ParsedTimestamp {
    ParsedTimestamp::Civil {
        datetime: must(
            CivilDateTime::new(year, date.0, date.1, time.0, time.1, time.2, 0),
            "civil date",
        ),
        offset: None,
    }
}

/// A civil timestamp with an offset of `seconds`.
pub fn with_offset(
    year: Option<i32>,
    date: (u8, u8),
    time: (u8, u8, u8),
    seconds: i32,
) -> ParsedTimestamp {
    match naive(year, date, time) {
        ParsedTimestamp::Civil { datetime, .. } => ParsedTimestamp::Civil {
            datetime,
            offset: UtcOffset::from_seconds(seconds),
        },
        other => other,
    }
}

/// The UTC instant of a date and time written in UTC.
pub fn utc(year: i32, date: (u8, u8), time: (u8, u8, u8)) -> UtcTimestamp {
    let datetime = must(
        CivilDateTime::new(Some(year), date.0, date.1, time.0, time.1, time.2, 0),
        "civil date",
    );
    must(datetime.to_utc(UtcOffset::UTC).ok_or("no year"), "to utc")
}
