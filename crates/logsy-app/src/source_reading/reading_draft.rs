//! What the user enters for one source before it is applied: a profile, the
//! time zone and the year as typed. It turns them into a
//! [`ReadingChoice`] and says whether that can be applied. The setup drawer
//! and the table of sources both draw one.

use logsy_parser::{BuiltinProfile, ParserProfile, PlacingNeeds, ProfileLimits, SourceTimeZone};

use super::{YourProfile, check_needs};
use crate::{ReadingChoice, ReadingChoiceError};

/// The profile that is chosen in a draft.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum DraftProfile {
    /// The source is not read in time order: "Don't read this file".
    #[default]
    None,
    /// A built-in profile.
    Builtin(BuiltinProfile),
    /// A profile of the user's, which is none of the built-in ones: loaded,
    /// saved from the editor or brought back by a workspace. The draft
    /// holds its text.
    Yours,
}

/// What is entered for one source.
#[derive(Clone, Debug)]
pub(crate) struct ReadingDraft {
    before: ReadingChoice,
    /// The profile of the user's that is chosen, or that the source has.
    yours: Option<YourProfile>,
    pub(crate) profile: DraftProfile,
    /// The time zone as typed.
    pub(crate) zone: String,
    /// The year as typed.
    pub(crate) year: String,
    /// What the times of a profile need, with the profile it was found for,
    /// so that its text is not read in every frame; `None` inside if the
    /// text cannot be read.
    needs: Option<(DraftProfile, Option<PlacingNeeds>)>,
}

impl ReadingDraft {
    /// What is entered for a source that is read as `before` says.
    pub(crate) fn new(before: ReadingChoice) -> Self {
        let (profile, yours) = match (before.builtin(), &before.profile) {
            (Some(builtin), _) => (DraftProfile::Builtin(builtin), None),
            (None, Some(text)) => (DraftProfile::Yours, Some(YourProfile::of_text(text, None))),
            (None, None) => (DraftProfile::None, None),
        };
        Self {
            zone: before.time_zone.clone().unwrap_or_default(),
            year: before
                .reference_year
                .map_or_else(String::new, |year| year.to_string()),
            before,
            yours,
            profile,
            needs: None,
        }
    }

    /// How the source is read now.
    pub(crate) fn before(&self) -> &ReadingChoice {
        &self.before
    }

    /// The profile of the user's that is chosen or that the source has;
    /// `None` if there is none such.
    pub(crate) fn yours(&self) -> Option<&YourProfile> {
        self.yours.as_ref()
    }

    /// Chooses `profile`, one of the user's.
    pub(crate) fn choose_yours(&mut self, profile: YourProfile) {
        self.profile = DraftProfile::Yours;
        self.yours = Some(profile);
        // Its text can be another one than the profile of the same kind
        // before.
        self.needs = None;
    }

    /// What the chosen profile's times need; `None` without a profile or if
    /// its text cannot be read. Read again only when another profile is
    /// chosen.
    pub(crate) fn needs(&mut self) -> Option<PlacingNeeds> {
        if let Some((profile, needs)) = self.needs
            && profile == self.profile
        {
            return needs;
        }
        let text = match self.profile {
            DraftProfile::None => None,
            DraftProfile::Builtin(builtin) => Some(builtin.text()),
            DraftProfile::Yours => self.yours.as_ref().map(|yours| yours.text.as_str()),
        };
        let limits = ProfileLimits::default();
        let needs = text.and_then(|text| ParserProfile::placing_needs_of(text, &limits));
        self.needs = Some((self.profile, needs));
        needs
    }

    /// What is not entered that the profile's times need, as
    /// [`ReadingChoice::check_placing`] says.
    pub(crate) fn lacks(&mut self) -> Option<ReadingChoiceError> {
        let needs = self.needs()?;
        let (zone, year) = (!self.zone.trim().is_empty(), !self.year.trim().is_empty());
        check_needs(needs, zone, year).err()
    }

    /// The choice as entered, or what is wrong with it, in a sentence.
    ///
    /// # Errors
    ///
    /// A time zone that is not known, a year that is not a number, or what
    /// [`ReadingChoice::check`] refuses.
    pub(crate) fn choice(&self) -> Result<ReadingChoice, String> {
        let mut choice = ReadingChoice::default();
        match self.profile {
            DraftProfile::None => {}
            // The text as it was, also with other line endings.
            DraftProfile::Builtin(builtin) if self.before.builtin() == Some(builtin) => {
                choice.profile = self.before.profile.clone();
            }
            DraftProfile::Builtin(builtin) => choice.set_builtin(Some(builtin)),
            DraftProfile::Yours => {
                choice.profile = self.yours.as_ref().map(|yours| yours.text.clone());
            }
        }
        let zone = self.zone.trim();
        if !zone.is_empty() {
            SourceTimeZone::from_name(zone).map_err(|error| error.to_string())?;
            choice.time_zone = Some(zone.to_owned());
        }
        let year = self.year.trim();
        if !year.is_empty() {
            let year = year
                .parse()
                .map_err(|_| "Enter the year as a whole number.")?;
            choice.reference_year = Some(year);
        }
        choice.check().map_err(|error| error.to_string())?;
        Ok(choice)
    }

    /// The choice as entered if it can be applied: also its events can be
    /// placed on the timeline (decision D-A).
    ///
    /// # Errors
    ///
    /// As [`Self::choice`], or what the profile's times lack.
    pub(crate) fn applicable(&self) -> Result<ReadingChoice, String> {
        let choice = self.choice()?;
        choice
            .check_placing()
            .map_err(|lacks| format!("{lacks}."))?;
        Ok(choice)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NO_ZONE: &str =
        "its times have no offset; enter a time zone such as UTC, Europe/Berlin or +05:30.";

    #[test]
    fn apply_is_refused_without_a_needed_zone_and_taken_with_one() {
        let mut draft = ReadingDraft::new(ReadingChoice::default());
        assert_eq!(draft.profile, DraftProfile::None);
        assert_eq!(draft.applicable(), Ok(ReadingChoice::default()));
        draft.profile = DraftProfile::Builtin(BuiltinProfile::GenericText);
        assert_eq!(draft.lacks(), Some(ReadingChoiceError::NoTimeZone));
        assert_eq!(draft.applicable(), Err(NO_ZONE.to_owned()));
        draft.zone = " UTC ".to_owned();
        assert_eq!(draft.lacks(), None);
        let choice = draft.applicable();
        assert_eq!(choice.map(|one| one.time_zone), Ok(Some("UTC".to_owned())));
        draft.profile = DraftProfile::Builtin(BuiltinProfile::GenericTextUtc);
        draft.zone.clear();
        assert_eq!(draft.lacks(), None);
        assert!(draft.applicable().is_ok());
    }

    #[test]
    fn a_zone_or_year_that_cannot_be_used_is_said() {
        let mut draft = ReadingDraft::new(ReadingChoice::default());
        draft.profile = DraftProfile::Builtin(BuiltinProfile::GenericText);
        draft.zone = "Nowhere/Atlantis".to_owned();
        assert!(draft.choice().is_err());
        draft.zone = "+05:30".to_owned();
        draft.year = "twenty".to_owned();
        assert_eq!(
            draft.choice(),
            Err("Enter the year as a whole number.".to_owned())
        );
        draft.year = "10000".to_owned();
        assert_eq!(
            draft.choice(),
            Err("the year 10000 is not between 0 and 9999".to_owned())
        );
        draft.year = "2025".to_owned();
        assert_eq!(draft.choice().map(|one| one.reference_year), Ok(Some(2025)));
    }

    #[test]
    fn a_saved_profile_and_the_text_of_a_builtin_are_kept_as_they_were() {
        let saved = "schema_version = 1\nname = \"Store application log\"\n";
        let before = ReadingChoice {
            profile: Some(saved.to_owned()),
            ..ReadingChoice::default()
        };
        let draft = ReadingDraft::new(before.clone());
        assert_eq!(draft.profile, DraftProfile::Yours);
        let name = draft.yours().map(|yours| yours.name.as_str());
        assert_eq!(name, Some("Store application log"));
        assert_eq!(draft.choice(), Ok(before));
        let crlf = BuiltinProfile::JsonLines.text().replace('\n', "\r\n");
        let before = ReadingChoice {
            profile: Some(crlf),
            ..ReadingChoice::default()
        };
        let draft = ReadingDraft::new(before.clone());
        assert_eq!(
            draft.profile,
            DraftProfile::Builtin(BuiltinProfile::JsonLines)
        );
        assert_eq!(draft.choice(), Ok(before));
    }

    #[test]
    fn a_profile_of_yours_is_chosen_with_its_text_and_what_its_times_need() {
        let mut draft = ReadingDraft::new(ReadingChoice::default());
        let zoneless = BuiltinProfile::GenericText
            .text()
            .replace("name = \"Generic timestamped text\"", "name = \"Mine\"");
        draft.choose_yours(YourProfile::of_text(&zoneless, None));
        assert_eq!(draft.profile, DraftProfile::Yours);
        assert_eq!(draft.lacks(), Some(ReadingChoiceError::NoTimeZone));
        let utc = BuiltinProfile::GenericTextUtc.text().replace(
            "name = \"Generic timestamped text, UTC\"",
            "name = \"Mine, UTC\"",
        );
        draft.choose_yours(YourProfile::of_text(&utc, None));
        assert_eq!(
            draft.lacks(),
            None,
            "what the other text needed is not kept"
        );
        assert_eq!(draft.choice().map(|choice| choice.profile), Ok(Some(utc)));
    }
}
