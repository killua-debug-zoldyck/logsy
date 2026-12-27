//! The one label that says how a source is read, as the sources sidebar
//! and the table of sources show it.

use std::fmt;

use logsy_parser::{ParserProfile, ProfileLimits};

use crate::{ReadingChoice, ReadingChoiceError, SourceStage, Suggested};

/// How a source is read, in one word or a few.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ReadingLabel {
    /// It is read with the profile of this name.
    Profile(String),
    /// Its profile, chosen or suggested, needs a time zone that is not
    /// given.
    NeedsTimeZone,
    /// Its profile, chosen or suggested, needs a year that is not given.
    NeedsYear,
    /// It has no profile, and one is suggested that needs nothing more.
    SetUp,
    /// It is read as text only: the user chose not to read it in time
    /// order, or no built-in profile reads it.
    TextOnly,
    /// The file is being opened or looked at for a suggestion.
    Looking,
    /// The file is missing or cannot be read, for this reason.
    CannotRead(String),
}

/// What decides the label of one source.
pub(crate) struct LabelInput<'a> {
    pub(crate) stage: &'a SourceStage,
    pub(crate) choice: &'a ReadingChoice,
    /// Whether the user chose not to read it in this session.
    pub(crate) declined: bool,
    pub(crate) suggested: Option<&'a Suggested>,
}

impl ReadingLabel {
    /// The label of the source that `input` describes.
    pub(crate) fn of(input: &LabelInput<'_>) -> Self {
        match input.stage {
            SourceStage::Failed { reason } => Self::CannotRead(reason.clone()),
            SourceStage::Opening => Self::Looking,
            SourceStage::Open(_) => Self::of_open(input),
        }
    }

    /// The label of a source whose file is open.
    fn of_open(input: &LabelInput<'_>) -> Self {
        if let Some(text) = &input.choice.profile {
            return match input.choice.check_placing() {
                Err(ReadingChoiceError::NoTimeZone) => Self::NeedsTimeZone,
                Err(ReadingChoiceError::NoYear) => Self::NeedsYear,
                _ => {
                    let name = ParserProfile::name_of(text, &ProfileLimits::default());
                    Self::Profile(name.unwrap_or_else(|| "Saved profile".to_owned()))
                }
            };
        }
        if input.declined {
            return Self::TextOnly;
        }
        match input.suggested {
            None | Some(Suggested::Waiting) => Self::Looking,
            Some(Suggested::Failed(why)) => Self::CannotRead(why.clone()),
            Some(Suggested::Ready(found)) => match found.profile {
                None => Self::TextOnly,
                Some(builtin) if found.count(builtin).need_zone > 0 => Self::NeedsTimeZone,
                Some(builtin) if found.count(builtin).need_year > 0 => Self::NeedsYear,
                Some(_) => Self::SetUp,
            },
        }
    }

    /// Whether the source is read in time order with it.
    pub fn is_read(&self) -> bool {
        matches!(self, Self::Profile(_))
    }
}

impl fmt::Display for ReadingLabel {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Profile(name) => formatter.write_str(name),
            Self::NeedsTimeZone => formatter.write_str("Needs a time zone"),
            Self::NeedsYear => formatter.write_str("Needs a year"),
            Self::SetUp => formatter.write_str("Set up"),
            Self::TextOnly => formatter.write_str("Text only"),
            Self::Looking => formatter.write_str("Looking at the file"),
            Self::CannotRead(why) => write!(formatter, "Cannot be read: {why}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use logsy_parser::BuiltinProfile;

    use super::*;
    use crate::{ProfileCount, ReadingSuggestion};

    fn suggested(builtin: Option<BuiltinProfile>, count: ProfileCount) -> Suggested {
        let mut found = ReadingSuggestion {
            profile: builtin,
            ..ReadingSuggestion::default()
        };
        if let Some(place) =
            builtin.and_then(|one| BuiltinProfile::ALL.iter().position(|b| *b == one))
        {
            found.counts[place] = count;
        }
        Suggested::Ready(Box::new(found))
    }

    fn label(choice: &ReadingChoice, declined: bool, found: Option<&Suggested>) -> ReadingLabel {
        // A stage with an open file needs a file; the rule looks only at
        // whether it failed or is opening, so those are tested apart.
        let input = LabelInput {
            stage: &SourceStage::Opening,
            choice,
            declined,
            suggested: found,
        };
        assert_eq!(ReadingLabel::of(&input), ReadingLabel::Looking);
        ReadingLabel::of_open(&input)
    }

    #[test]
    fn each_state_has_its_label() {
        let none = ReadingChoice::default();
        let placed = ProfileCount {
            records: 10,
            placed: 10,
            ..ProfileCount::default()
        };
        let zoneless = ProfileCount {
            records: 10,
            need_zone: 10,
            ..ProfileCount::default()
        };
        let yearless = ProfileCount {
            records: 10,
            need_year: 10,
            ..ProfileCount::default()
        };
        let utc = suggested(Some(BuiltinProfile::GenericTextUtc), placed);
        let generic = suggested(Some(BuiltinProfile::GenericText), zoneless);
        let syslog = suggested(Some(BuiltinProfile::GenericText), yearless);
        let nothing = suggested(None, ProfileCount::default());
        assert_eq!(label(&none, false, Some(&utc)), ReadingLabel::SetUp);
        assert_eq!(
            label(&none, false, Some(&generic)),
            ReadingLabel::NeedsTimeZone
        );
        assert_eq!(label(&none, false, Some(&syslog)), ReadingLabel::NeedsYear);
        assert_eq!(label(&none, false, Some(&nothing)), ReadingLabel::TextOnly);
        assert_eq!(label(&none, true, Some(&utc)), ReadingLabel::TextOnly);
        assert_eq!(label(&none, false, None), ReadingLabel::Looking);
        assert_eq!(
            label(&none, false, Some(&Suggested::Waiting)),
            ReadingLabel::Looking
        );
        let failed = Suggested::Failed("access is denied".to_owned());
        assert_eq!(
            label(&none, false, Some(&failed)).to_string(),
            "Cannot be read: access is denied"
        );
        let mut chosen = ReadingChoice::default();
        chosen.set_builtin(Some(BuiltinProfile::GenericText));
        assert_eq!(
            label(&chosen, false, Some(&utc)),
            ReadingLabel::NeedsTimeZone
        );
        chosen.time_zone = Some("UTC".to_owned());
        let read = label(&chosen, true, Some(&utc));
        assert_eq!(read.to_string(), "Generic timestamped text");
        assert!(read.is_read());
        chosen.profile = Some("schema_version = 1\nname = \"Mine\"\n".to_owned());
        assert_eq!(label(&chosen, false, None).to_string(), "Mine");
        chosen.profile = Some("not a profile".to_owned());
        assert_eq!(label(&chosen, false, None).to_string(), "Saved profile");
    }

    #[test]
    fn a_file_that_failed_to_open_says_why() {
        let input = LabelInput {
            stage: &SourceStage::Failed {
                reason: "the file was not found".to_owned(),
            },
            choice: &ReadingChoice::default(),
            declined: false,
            suggested: None,
        };
        assert_eq!(
            ReadingLabel::of(&input).to_string(),
            "Cannot be read: the file was not found"
        );
    }
}
