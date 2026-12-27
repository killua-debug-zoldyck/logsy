use jiff::civil::DateTime;
use jiff::tz::{AmbiguousOffset, Offset, TimeZone};

use crate::timestamp_reading::read_offset;
use crate::windows_zone_names::WINDOWS_TO_IANA;
use crate::{CivilDateTime, TimeZoneError, UtcOffset};

/// The time zone a source's clock was set to, for timestamps written
/// without an offset: an IANA zone from the bundled time zone database, a
/// Windows zone name mapped to its IANA zone, or a fixed offset such
/// as `+05:30`.
///
/// IANA rules come from `jiff`'s bundled copy of the IANA Time Zone
/// Database, so results do not depend on the machine's configuration (see
/// ADR 0004 for the update policy). Windows names are mapped with the CLDR
/// `windowsZones.xml` table vendored in this crate.
#[derive(Clone, Debug)]
pub struct SourceTimeZone {
    name: String,
    iana: Option<String>,
    zone: TimeZone,
}

/// The offset a zone gives a local date and time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum LocalOffset {
    /// One offset: the usual case.
    Exact(UtcOffset),
    /// The local time happens twice, when clocks go back: first at
    /// `earlier`, then at `later`.
    Repeated {
        earlier: UtcOffset,
        later: UtcOffset,
    },
    /// The local time never happens, when clocks go forward; `before` is
    /// the offset in force before the change.
    Skipped { before: UtcOffset },
}

impl SourceTimeZone {
    /// Resolves `name`: a fixed offset (`+05:30`, `-0300`, `Z`), else an
    /// IANA name (`America/Toronto`, `UTC`, `Etc/GMT+5`), else a Windows
    /// zone name (`Eastern Standard Time`, any letter case), which is mapped
    /// to its IANA zone with the CLDR default mapping.
    ///
    /// # Errors
    ///
    /// Returns [`TimeZoneError::UnsupportedWindowsZone`] for a name that
    /// looks like a Windows zone name (it contains a space, or is `UTC`
    /// followed by a signed hour such as `UTC-11`) but is not in the CLDR
    /// mapping, and [`TimeZoneError::UnknownZone`] for any other name that
    /// does not resolve.
    pub fn from_name(name: &str) -> Result<Self, TimeZoneError> {
        if let Some(offset) = read_offset(name)
            && let Ok(fixed) = Offset::from_seconds(offset.seconds())
        {
            return Ok(Self::resolved(name, None, TimeZone::fixed(fixed)));
        }
        if let Ok(zone) = jiff::tz::db().get(name) {
            return Ok(Self::resolved(name, Some(name), zone));
        }
        let mapped = WINDOWS_TO_IANA
            .iter()
            .find(|(windows, _)| windows.eq_ignore_ascii_case(name))
            .and_then(|(_, iana)| Some((*iana, jiff::tz::db().get(iana).ok()?)));
        match mapped {
            Some((iana, zone)) => Ok(Self::resolved(name, Some(iana), zone)),
            None if looks_like_windows_name(name) => Err(TimeZoneError::UnsupportedWindowsZone {
                name: name.to_owned(),
            }),
            None => Err(TimeZoneError::UnknownZone {
                name: name.to_owned(),
            }),
        }
    }

    fn resolved(name: &str, iana: Option<&str>, zone: TimeZone) -> Self {
        Self {
            name: name.to_owned(),
            iana: iana.map(str::to_owned),
            zone,
        }
    }

    /// The IANA zone used: the name itself for an IANA name, the mapped zone
    /// for a Windows name, and `None` for a fixed offset.
    pub fn iana_name(&self) -> Option<&str> {
        self.iana.as_deref()
    }

    /// The name as given.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The offset this zone gives `datetime`, which must have a year.
    /// Returns `None` without a year or outside the zone database's range.
    pub(crate) fn local_offset(&self, datetime: CivilDateTime) -> Option<LocalOffset> {
        let local = DateTime::new(
            i16::try_from(datetime.year()?).ok()?,
            i8::try_from(datetime.month()).ok()?,
            i8::try_from(datetime.day()).ok()?,
            i8::try_from(datetime.hour()).ok()?,
            i8::try_from(datetime.minute()).ok()?,
            i8::try_from(datetime.second()).ok()?,
            i32::try_from(datetime.nanosecond()).ok()?,
        )
        .ok()?;
        let offset = |offset: Offset| UtcOffset::from_seconds(offset.seconds());
        Some(match self.zone.to_ambiguous_timestamp(local).offset() {
            AmbiguousOffset::Unambiguous { offset: exact } => LocalOffset::Exact(offset(exact)?),
            AmbiguousOffset::Fold { before, after } => LocalOffset::Repeated {
                earlier: offset(before)?,
                later: offset(after)?,
            },
            AmbiguousOffset::Gap { before, .. } => LocalOffset::Skipped {
                before: offset(before)?,
            },
        })
    }
}

/// Windows zone names contain spaces (`W. Europe Standard Time`, `Russia
/// Time Zone 3`) or are `UTC` with a signed hour (`UTC-11`, `UTC+12`); IANA
/// names never contain spaces.
fn looks_like_windows_name(name: &str) -> bool {
    if name.contains(' ') {
        return true;
    }
    name.strip_prefix("UTC").is_some_and(|rest| {
        let mut chars = rest.chars();
        matches!(chars.next(), Some('+' | '-'))
            && chars.as_str().len() == 2
            && chars.all(|digit| digit.is_ascii_digit())
    })
}
