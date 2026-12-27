use std::path::Path;

use logsy_document::KeyLocation;
use logsy_parser::{ParserProfile, ProfileError, ProfileErrorKind, ProfileLimits};

use crate::document_file::{read_document_file, write_document_file};
use crate::{DefinitionError, DocumentKind, IfPresent, Workspace};

/// Why a parser profile could not be used or saved.
pub type ParserProfileError = DefinitionError<ProfileErrorKind>;

/// A parser profile with the text it was written in.
///
/// Profiles already have a versioned schema (`docs/how-it-works/parser-profiles.html`,
/// ADR 0003), so they are kept as that text, byte for byte, comments
/// included, and `logsy-parser` validates it each time it is read.
#[derive(Clone, Debug)]
pub struct SavedParserProfile {
    text: String,
    profile: ParserProfile,
}

impl SavedParserProfile {
    /// Validates a profile's `text` within `limits`.
    ///
    /// # Errors
    ///
    /// Returns [`ParserProfileError::Invalid`] with the key, line and column
    /// for a text that [`ParserProfile::parse`] refuses.
    pub fn parse(text: &str, limits: &ProfileLimits) -> Result<Self, ParserProfileError> {
        Ok(Self {
            profile: ParserProfile::parse(text, limits)?,
            text: text.to_owned(),
        })
    }

    /// The text, exactly as given.
    pub fn text(&self) -> &str {
        &self.text
    }

    /// The validated profile.
    pub fn profile(&self) -> &ParserProfile {
        &self.profile
    }
}

impl From<ProfileError> for ParserProfileError {
    fn from(error: ProfileError) -> Self {
        Self::Invalid {
            location: KeyLocation {
                key: error.key().to_owned(),
                at: error.location(),
            },
            problem: error.kind().clone(),
        }
    }
}

/// Reads and validates the parser profile file at `path`.
///
/// # Errors
///
/// Returns [`ParserProfileError::File`] if the file cannot be read or is not
/// UTF-8 text, and the errors of [`SavedParserProfile::parse`].
pub fn import_parser_profile(
    path: &Path,
    limits: &ProfileLimits,
) -> Result<SavedParserProfile, ParserProfileError> {
    SavedParserProfile::parse(&read_document_file(path, limits.max_profile_len())?, limits)
}

/// Writes `profile`'s text to a new file at `path`.
///
/// # Errors
///
/// Returns [`ParserProfileError::File`] if anything is at `path` (an export
/// never overwrites) or the file cannot be written.
pub fn export_parser_profile(
    path: &Path,
    profile: &SavedParserProfile,
) -> Result<(), ParserProfileError> {
    Ok(write_document_file(path, profile.text())?)
}

/// Saved parser profiles.
impl Workspace {
    /// Saves `profile` under its name.
    ///
    /// # Errors
    ///
    /// Returns [`ParserProfileError::Workspace`] with the errors of
    /// [`save_document`](Self::save_document).
    pub fn save_parser_profile(
        &mut self,
        profile: &SavedParserProfile,
        if_present: IfPresent,
    ) -> Result<(), ParserProfileError> {
        Ok(self.save_document(
            DocumentKind::ParserProfile,
            profile.profile().name(),
            profile.text(),
            if_present,
        )?)
    }

    /// The saved parser profile named `name`, validated again within
    /// `limits`, or `None` if there is none.
    ///
    /// # Errors
    ///
    /// Returns the errors of [`document`](Self::document) and
    /// [`SavedParserProfile::parse`].
    pub fn parser_profile(
        &self,
        name: &str,
        limits: &ProfileLimits,
    ) -> Result<Option<SavedParserProfile>, ParserProfileError> {
        self.document(DocumentKind::ParserProfile, name)?
            .map(|text| SavedParserProfile::parse(&text, limits))
            .transpose()
    }
}
