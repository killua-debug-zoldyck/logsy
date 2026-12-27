use crate::{TimestampFormat, TimestampRule};

/// What a profile's timestamps need, besides themselves, to be placed on the
/// UTC timeline. A source read with a profile that needs something it is not
/// given has events, but none of them has a place in time.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PlacingNeeds {
    /// The format writes no offset (`%z`) and is not Unix seconds (`%s`), and
    /// the profile names no `timezone`: the source's time zone is needed.
    pub time_zone: bool,
    /// The format writes no year (`%Y`) and is not Unix seconds: the year of
    /// the source's first timestamp is needed.
    pub year: bool,
}

impl PlacingNeeds {
    /// What timestamps in `format` need, when the profile names a zone or
    /// not.
    pub(crate) fn of_format(format: &TimestampFormat, profile_has_zone: bool) -> Self {
        Self {
            time_zone: !format.has_offset() && !profile_has_zone,
            year: !format.has_year(),
        }
    }

    /// What the timestamps of `rule` need; nothing without a rule, since
    /// then no event has a timestamp to place.
    pub(crate) fn of_rule(rule: Option<&TimestampRule>) -> Self {
        rule.map_or_else(Self::default, |rule| {
            Self::of_format(rule.format(), rule.zone().is_some())
        })
    }
}
