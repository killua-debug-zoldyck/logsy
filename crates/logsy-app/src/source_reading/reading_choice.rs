//! What the user chose for one source: a profile, a time zone and a year,
//! and whether its events can be placed on the timeline with them.

use std::error::Error;
use std::fmt;

use logsy_parser::{BuiltinProfile, ParserProfile, PlacingNeeds, ProfileLimits};
use logsy_workspace::{MAX_DOCUMENT_LEN, MAX_SAVED_LABEL_LEN};

/// The last year that a date of a log can have, as for
/// [`CivilDateTime`](logsy_parser::CivilDateTime).
const LAST_YEAR: i32 = 9999;

/// How the user chose to read one source in time order. It is what a saved
/// investigation keeps for the source. Whether the profile and the zone can be
/// used is found by the task that reads with them, because that compiles the
/// profile's patterns.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ReadingChoice {
    /// The text of the parser profile; `None` to leave the source out.
    pub profile: Option<String>,
    /// The zone of timestamps written without an offset.
    pub time_zone: Option<String>,
    /// The year of the first timestamp that is written without one.
    pub reference_year: Option<i32>,
}

/// Why a choice is not taken.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReadingChoiceError {
    /// The profile's text is longer than a saved investigation holds.
    ProfileTooLong {
        /// Its length in bytes.
        len: usize,
    },
    /// The zone's name is longer than a saved investigation holds.
    ZoneTooLong {
        /// Its length in bytes.
        len: usize,
    },
    /// No date has this year.
    Year {
        /// The year.
        year: i32,
    },
    /// The profile's times have no offset, and no time zone is given: no
    /// event could be placed on the timeline (decision D-A).
    NoTimeZone,
    /// The profile's times have no year, and no year is given: no event
    /// could be placed on the timeline.
    NoYear,
}

impl fmt::Display for ReadingChoiceError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ProfileTooLong { len } => write!(
                formatter,
                "the profile has {len} bytes, and at most {MAX_DOCUMENT_LEN} are allowed"
            ),
            Self::ZoneTooLong { len } => write!(
                formatter,
                "the time zone name has {len} bytes, and at most {MAX_SAVED_LABEL_LEN} are allowed"
            ),
            Self::Year { year } => {
                write!(
                    formatter,
                    "the year {year} is not between 0 and {LAST_YEAR}"
                )
            }
            Self::NoTimeZone => formatter.write_str(
                "its times have no offset; enter a time zone such as UTC, Europe/Berlin or +05:30",
            ),
            Self::NoYear => formatter.write_str(
                "its times have no year; enter the year of its first time, such as 2025",
            ),
        }
    }
}

impl Error for ReadingChoiceError {}

/// Whether a source whose profile `needs` this is given what it needs: a
/// time zone if `has_zone`, a year if `has_year`. The one rule behind
/// [`ReadingChoice::check_placing`].
///
/// # Errors
///
/// As [`ReadingChoice::check_placing`].
pub(crate) fn check_needs(
    needs: PlacingNeeds,
    has_zone: bool,
    has_year: bool,
) -> Result<(), ReadingChoiceError> {
    if needs.time_zone && !has_zone {
        return Err(ReadingChoiceError::NoTimeZone);
    }
    if needs.year && !has_year {
        return Err(ReadingChoiceError::NoYear);
    }
    Ok(())
}

impl ReadingChoice {
    /// Checks the sizes of the texts and the range of the year.
    ///
    /// # Errors
    ///
    /// Returns the first [`ReadingChoiceError`].
    pub fn check(&self) -> Result<(), ReadingChoiceError> {
        let len = |text: &Option<String>| text.as_ref().map_or(0, String::len);
        let profile = len(&self.profile);
        if profile > MAX_DOCUMENT_LEN {
            return Err(ReadingChoiceError::ProfileTooLong { len: profile });
        }
        let zone = len(&self.time_zone);
        if zone > MAX_SAVED_LABEL_LEN {
            return Err(ReadingChoiceError::ZoneTooLong { len: zone });
        }
        match self.reference_year {
            Some(year) if !(0..=LAST_YEAR).contains(&year) => {
                Err(ReadingChoiceError::Year { year })
            }
            _ => Ok(()),
        }
    }

    /// Checks that the events can be placed on the timeline: a profile whose
    /// times have no offset needs a time zone, and one whose times have no
    /// year needs a year. It reads the profile's text but compiles no
    /// pattern. A text that cannot be read passes: the task that reads with
    /// it says why it cannot be used.
    ///
    /// A saved investigation can hold a choice that fails this; it is opened
    /// as it is, and the charts say why nothing is placed.
    ///
    /// # Errors
    ///
    /// [`ReadingChoiceError::NoTimeZone`] or [`ReadingChoiceError::NoYear`].
    pub fn check_placing(&self) -> Result<(), ReadingChoiceError> {
        let Some(text) = self.profile.as_deref() else {
            return Ok(());
        };
        match ParserProfile::placing_needs_of(text, &ProfileLimits::default()) {
            Some(needs) => check_needs(
                needs,
                self.time_zone.is_some(),
                self.reference_year.is_some(),
            ),
            None => Ok(()),
        }
    }

    /// The built-in profile that is chosen, if the text is one of them.
    pub fn builtin(&self) -> Option<BuiltinProfile> {
        // A checkout can turn the line endings of the built-in texts into
        // CRLF, and a saved investigation keeps those it was saved with.
        let bare = |text: &str| text.replace('\r', "");
        let chosen = bare(self.profile.as_deref()?);
        BuiltinProfile::ALL
            .into_iter()
            .find(|builtin| bare(builtin.text()) == chosen)
    }

    /// Chooses a built-in profile, or no profile.
    pub fn set_builtin(&mut self, profile: Option<BuiltinProfile>) {
        self.profile = profile.map(|builtin| builtin.text().to_owned());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_builtin_is_recognised_with_either_line_ending() {
        for builtin in BuiltinProfile::ALL {
            let mut choice = ReadingChoice::default();
            choice.set_builtin(Some(builtin));
            assert_eq!(choice.builtin(), Some(builtin));
            let lf = builtin.text().replace('\r', "");
            for text in [lf.clone(), lf.replace('\n', "\r\n")] {
                choice.profile = Some(text);
                assert_eq!(choice.builtin(), Some(builtin));
            }
        }
    }

    #[test]
    fn a_changed_text_is_not_the_builtin_and_none_is_no_profile() {
        let mut choice = ReadingChoice::default();
        choice.set_builtin(Some(BuiltinProfile::Log4j));
        let text = choice.profile.clone().unwrap_or_default();
        choice.profile = Some(format!("{text}# mine\n"));
        assert_eq!(choice.builtin(), None);
        choice.set_builtin(None);
        assert_eq!(choice.profile, None);
    }

    /// Generic timestamped text as Logsy wrote it before it read bracketed
    /// levels (UI redesign phase 2), as a saved investigation keeps it.
    const GENERIC_TEXT_BEFORE_BRACKETS: &str = "\
# Built-in profile: generic timestamped text.
# 2026-03-01 09:15:00.123 INFO  Service started
# The fraction may have one to nine digits; the level is the word after
# the time. Lines without a timestamp (stack traces) join the event above.
# No time zone: the source's zone is chosen when the source is opened.
schema_version = 1
name = \"Generic timestamped text\"

[timestamp]
pattern = '^(?<timestamp>\\d{4}-\\d{2}-\\d{2} \\d{2}:\\d{2}:\\d{2}\\.\\d{1,9})'
format = \"%Y-%m-%d %H:%M:%S.%f\"

[severity]
pattern = '^\\S+ \\S+ (?<severity>[A-Za-z]+)'

[multiline]
strategy = \"timestamp_boundary\"
";

    #[test]
    fn the_text_of_a_builtin_before_it_changed_is_a_saved_profile() {
        // Decided: the saved text is kept and read as it was saved, so it is
        // not shown as the built-in, which now reads more.
        let choice = ReadingChoice {
            profile: Some(GENERIC_TEXT_BEFORE_BRACKETS.to_owned()),
            ..ReadingChoice::default()
        };
        assert!(
            ParserProfile::parse(GENERIC_TEXT_BEFORE_BRACKETS, &ProfileLimits::default()).is_ok()
        );
        assert_eq!(choice.builtin(), None);
    }

    #[test]
    fn what_a_saved_investigation_could_not_hold_is_refused() {
        let ok = ReadingChoice {
            profile: Some("p".repeat(MAX_DOCUMENT_LEN)),
            time_zone: Some("z".repeat(MAX_SAVED_LABEL_LEN)),
            reference_year: Some(9999),
        };
        assert_eq!(ok.check(), Ok(()));
        let long = ReadingChoice {
            profile: Some("p".repeat(MAX_DOCUMENT_LEN + 1)),
            ..ReadingChoice::default()
        };
        let len = MAX_DOCUMENT_LEN + 1;
        assert_eq!(
            long.check(),
            Err(ReadingChoiceError::ProfileTooLong { len })
        );
        let long = ReadingChoice {
            time_zone: Some("z".repeat(MAX_SAVED_LABEL_LEN + 1)),
            ..ReadingChoice::default()
        };
        let len = MAX_SAVED_LABEL_LEN + 1;
        assert_eq!(long.check(), Err(ReadingChoiceError::ZoneTooLong { len }));
        for year in [-1, 10_000] {
            let choice = ReadingChoice {
                reference_year: Some(year),
                ..ReadingChoice::default()
            };
            assert_eq!(choice.check(), Err(ReadingChoiceError::Year { year }));
        }
    }

    fn zoneless_without_year() -> String {
        "schema_version = 1\nname = \"Syslog-like\"\n[timestamp]\n\
         pattern = '^(?<timestamp>\\S+ +\\d+ \\S+)'\nformat = \"%b %e %H:%M:%S\"\n"
            .to_owned()
    }

    #[test]
    fn a_profile_whose_times_need_a_zone_or_a_year_is_refused_without_them() {
        let mut choice = ReadingChoice::default();
        assert_eq!(
            choice.check_placing(),
            Ok(()),
            "no profile, nothing to place"
        );
        choice.set_builtin(Some(BuiltinProfile::GenericText));
        assert_eq!(choice.check_placing(), Err(ReadingChoiceError::NoTimeZone));
        choice.time_zone = Some("UTC".to_owned());
        assert_eq!(choice.check_placing(), Ok(()));
        for builtin in [BuiltinProfile::JsonLines, BuiltinProfile::IisW3c] {
            choice.set_builtin(Some(builtin));
            choice.time_zone = None;
            assert_eq!(choice.check_placing(), Ok(()), "{builtin:?}");
        }
        choice.profile = Some(zoneless_without_year());
        assert_eq!(choice.check_placing(), Err(ReadingChoiceError::NoTimeZone));
        choice.time_zone = Some("+05:30".to_owned());
        assert_eq!(choice.check_placing(), Err(ReadingChoiceError::NoYear));
        choice.reference_year = Some(2025);
        assert_eq!(choice.check_placing(), Ok(()));
        choice.profile = Some("not a profile".to_owned());
        choice.time_zone = None;
        assert_eq!(choice.check_placing(), Ok(()), "the reading task says why");
    }

    #[test]
    fn the_reasons_say_what_to_enter() {
        assert_eq!(
            ReadingChoiceError::NoTimeZone.to_string(),
            "its times have no offset; enter a time zone such as UTC, Europe/Berlin or +05:30"
        );
        assert_eq!(
            ReadingChoiceError::NoYear.to_string(),
            "its times have no year; enter the year of its first time, such as 2025"
        );
    }
}
