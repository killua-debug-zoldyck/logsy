//! A choice made ready to read with: the parsed profile and the zone.

use std::error::Error;
use std::fmt;

use logsy_io::{PositionedReader, ResolvedEncoding};
use logsy_model::{FileGeneration, SourceId};
use logsy_parser::{
    FieldSource, ParserProfile, ProfileError, ProfileLimits, SourceTimeZone, TimeZoneError,
    TimedSource,
};

use super::ReadingChoice;

/// Why a source cannot be read in time order.
#[derive(Debug)]
pub enum ReadingProblem {
    /// The user chose no profile for it.
    NotChosen,
    /// Its profile cannot be used.
    Profile(ProfileError),
    /// Its time zone is not known.
    Zone(TimeZoneError),
}

impl fmt::Display for ReadingProblem {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotChosen => formatter.write_str("no profile is chosen for it"),
            Self::Profile(error) => write!(formatter, "its profile cannot be used: {error}"),
            Self::Zone(error) => write!(formatter, "its time zone cannot be used: {error}"),
        }
    }
}

impl Error for ReadingProblem {}

/// A parsed profile with the zone and the year of one source.
#[derive(Debug)]
pub(crate) struct SourceReading {
    pub(crate) profile: ParserProfile,
    pub(crate) zone: Option<SourceTimeZone>,
    pub(crate) reference_year: Option<i32>,
}

impl ReadingChoice {
    /// Parses the chosen profile, which compiles its patterns, so call it on a
    /// worker.
    pub(crate) fn resolve(&self, limits: &ProfileLimits) -> Result<SourceReading, ReadingProblem> {
        let text = self.profile.as_deref().ok_or(ReadingProblem::NotChosen)?;
        let profile = ParserProfile::parse(text, limits).map_err(ReadingProblem::Profile)?;
        let zone = self.time_zone.as_deref().map(SourceTimeZone::from_name);
        Ok(SourceReading {
            profile,
            zone: zone.transpose().map_err(ReadingProblem::Zone)?,
            reference_year: self.reference_year,
        })
    }
}

impl SourceReading {
    /// The open source as the parser reads it over time.
    pub(crate) fn timed_source<'a>(
        &'a self,
        reader: &'a PositionedReader,
        encoding: ResolvedEncoding,
        source: SourceId,
        generation: FileGeneration,
    ) -> TimedSource<'a> {
        TimedSource {
            source: FieldSource {
                reader,
                encoding,
                profile: &self.profile,
                source,
                generation,
            },
            zone: self.zone.as_ref(),
            reference_year: self.reference_year,
        }
    }
}

#[cfg(test)]
mod tests {
    use logsy_parser::BuiltinProfile;

    use super::*;

    fn chosen(zone: Option<&str>) -> ReadingChoice {
        let mut choice = ReadingChoice {
            time_zone: zone.map(str::to_owned),
            reference_year: Some(2026),
            ..ReadingChoice::default()
        };
        choice.set_builtin(Some(BuiltinProfile::GenericText));
        choice
    }

    fn resolve(choice: &ReadingChoice) -> Result<SourceReading, ReadingProblem> {
        choice.resolve(&ProfileLimits::default())
    }

    #[test]
    fn a_chosen_profile_zone_and_year_are_ready_to_read_with() {
        let reading = resolve(&chosen(Some("+01:00")));
        let reading = reading.unwrap_or_else(|problem| panic!("{problem}"));
        assert_eq!(reading.profile.name(), "Generic timestamped text");
        let zone = reading.zone.as_ref().map(SourceTimeZone::name);
        assert_eq!(zone, Some("+01:00"));
        assert_eq!(reading.reference_year, Some(2026));
        let without = resolve(&chosen(None)).map(|reading| reading.zone.is_none());
        assert!(matches!(without, Ok(true)));
    }

    #[test]
    fn what_cannot_be_used_is_said_and_nothing_is_assumed() {
        let none = resolve(&ReadingChoice::default());
        assert!(matches!(none, Err(ReadingProblem::NotChosen)));
        let bad = ReadingChoice {
            profile: Some("not a profile".to_owned()),
            ..ReadingChoice::default()
        };
        assert!(matches!(resolve(&bad), Err(ReadingProblem::Profile(_))));
        let bad = resolve(&chosen(Some("Nowhere/Town")));
        assert!(matches!(bad, Err(ReadingProblem::Zone(_))));
    }
}
