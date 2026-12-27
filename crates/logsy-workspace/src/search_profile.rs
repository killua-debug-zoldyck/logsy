use std::path::Path;

use logsy_document::{DocumentErrorKind, KeyLocation};
use logsy_search::{MAX_QUERY_PATTERNS, Query, RegexLimits};

use crate::document_file::{read_document_file, write_document_file};
use crate::document_name::name_problem;
use crate::search_profile_format::{parse_search_profile, write_search_profile};
use crate::{
    DefinitionError, DocumentKind, IfPresent, PatternSpec, SearchProfileProblem, Workspace,
};

/// The search profile schema version this Logsy reads and writes.
pub const SEARCH_PROFILE_SCHEMA_VERSION: u32 = 1;

/// Largest search profile text, in bytes. 32 patterns, the most a query
/// takes, fit many times over.
pub const MAX_SEARCH_PROFILE_LEN: usize = 64 * 1024;

/// Why a search profile could not be used or saved.
pub type SearchProfileError = DefinitionError<SearchProfileProblem>;

/// The text format's name of the include list.
pub(crate) const INCLUDE: &str = "include";
/// The text format's name of the exclude list.
pub(crate) const EXCLUDE: &str = "exclude";

/// The part of a profile a problem is about.
#[derive(Clone, Copy)]
pub(crate) enum Place {
    Name,
    Include,
    Pattern {
        list: &'static str,
        index: usize,
        key: &'static str,
    },
}

/// A reusable search: a name, include patterns and exclude patterns.
///
/// A value of this type is always valid: its patterns were compiled as a live
/// query's are, by `logsy-search`, within the caller's [`RegexLimits`] and
/// the limit on patterns per query. The limits are not part of the profile,
/// so a profile from someone else cannot raise them.
#[derive(Clone, Debug)]
pub struct SearchProfile {
    name: String,
    include: Vec<PatternSpec>,
    exclude: Vec<PatternSpec>,
    query: Query,
}

impl SearchProfile {
    /// A profile named `name`, validated by compiling it within `limits`.
    ///
    /// # Errors
    ///
    /// Returns [`SearchProfileError::Invalid`], locating the name or the
    /// pattern, for an unusable name, no include pattern, more than
    /// [`MAX_QUERY_PATTERNS`] patterns, a pattern that a live search would
    /// refuse, or a text above [`MAX_SEARCH_PROFILE_LEN`], which could not be
    /// read back.
    pub fn new(
        name: &str,
        include: Vec<PatternSpec>,
        exclude: Vec<PatternSpec>,
        limits: &RegexLimits,
    ) -> Result<Self, SearchProfileError> {
        Self::checked(name, include, exclude, limits, |place| KeyLocation {
            key: match place {
                Place::Name => "name".to_owned(),
                Place::Include => INCLUDE.to_owned(),
                Place::Pattern { list, index, key } => format!("{list}[{index}].{key}"),
            },
            at: None,
        })
    }

    /// Validates the parts, locating a problem with `locate`.
    pub(crate) fn checked(
        name: &str,
        include: Vec<PatternSpec>,
        exclude: Vec<PatternSpec>,
        limits: &RegexLimits,
        locate: impl Fn(Place) -> KeyLocation,
    ) -> Result<Self, SearchProfileError> {
        let invalid = |place, problem| DefinitionError::Invalid {
            location: locate(place),
            problem,
        };
        if let Some(reason) = name_problem(name) {
            return Err(invalid(Place::Name, SearchProfileProblem::Name { reason }));
        }
        if include.is_empty() {
            return Err(invalid(
                Place::Include,
                SearchProfileProblem::NoIncludePattern,
            ));
        }
        // Counted before compiling, which is the expensive part.
        let count = include.len() + exclude.len();
        let too_many = || {
            invalid(
                Place::Include,
                SearchProfileProblem::TooManyPatterns { count },
            )
        };
        if count > MAX_QUERY_PATTERNS {
            return Err(too_many());
        }
        let compile = |list: &'static str, patterns: &[PatternSpec]| {
            let compiled = patterns.iter().enumerate().map(|(index, pattern)| {
                let key = pattern.key();
                pattern.compile(limits).map_err(|error| {
                    invalid(
                        Place::Pattern { list, index, key },
                        SearchProfileProblem::Pattern(error),
                    )
                })
            });
            compiled.collect::<Result<Vec<_>, _>>()
        };
        // The query repeats the two count checks above.
        let query = Query::new(compile(INCLUDE, &include)?, compile(EXCLUDE, &exclude)?)
            .map_err(|_| too_many())?;
        let profile = Self {
            name: name.to_owned(),
            include,
            exclude,
            query,
        };
        // What is saved or exported must be readable again.
        let len = profile.to_text().len();
        if len > MAX_SEARCH_PROFILE_LEN {
            let kind = DocumentErrorKind::TooLarge {
                len,
                max: MAX_SEARCH_PROFILE_LEN,
            };
            return Err(invalid(
                Place::Include,
                SearchProfileProblem::Document(kind),
            ));
        }
        Ok(profile)
    }

    /// Reads a profile's text, validating it as [`new`](Self::new) does.
    ///
    /// # Errors
    ///
    /// Returns [`SearchProfileError::Invalid`], with the key and line, for a
    /// text above [`MAX_SEARCH_PROFILE_LEN`], invalid TOML, another schema
    /// version, an unknown key, and the errors of [`new`](Self::new).
    pub fn parse(text: &str, limits: &RegexLimits) -> Result<Self, SearchProfileError> {
        parse_search_profile(text, limits)
    }

    /// The profile's text, with every option written out.
    /// [`parse`](Self::parse) reads it back to an equal profile.
    pub fn to_text(&self) -> String {
        write_search_profile(self)
    }

    /// The profile's name.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The include patterns, in the order that search results refer to.
    pub fn include(&self) -> &[PatternSpec] {
        &self.include
    }

    /// The exclude patterns.
    pub fn exclude(&self) -> &[PatternSpec] {
        &self.exclude
    }

    /// The compiled query, ready for `logsy-search`.
    pub fn query(&self) -> &Query {
        &self.query
    }
}

/// Reads and validates the search profile file at `path`. Everything happens
/// on this computer; a profile never causes a network request.
///
/// # Errors
///
/// Returns [`SearchProfileError::File`] if the file cannot be read or is not
/// UTF-8 text, and the errors of [`SearchProfile::parse`].
pub fn import_search_profile(
    path: &Path,
    limits: &RegexLimits,
) -> Result<SearchProfile, SearchProfileError> {
    SearchProfile::parse(&read_document_file(path, MAX_SEARCH_PROFILE_LEN)?, limits)
}

/// Writes `profile` to a new file at `path`.
///
/// # Errors
///
/// Returns [`SearchProfileError::File`] if anything is at `path` (an export
/// never overwrites) or the file cannot be written.
pub fn export_search_profile(
    path: &Path,
    profile: &SearchProfile,
) -> Result<(), SearchProfileError> {
    Ok(write_document_file(path, &profile.to_text())?)
}

/// Saved search profiles.
impl Workspace {
    /// Saves `profile` under its name.
    ///
    /// # Errors
    ///
    /// Returns [`SearchProfileError::Workspace`] with the errors of
    /// [`save_document`](Self::save_document).
    pub fn save_search_profile(
        &mut self,
        profile: &SearchProfile,
        if_present: IfPresent,
    ) -> Result<(), SearchProfileError> {
        Ok(self.save_document(
            DocumentKind::SearchProfile,
            profile.name(),
            &profile.to_text(),
            if_present,
        )?)
    }

    /// The saved search profile named `name`, validated again within
    /// `limits`, or `None` if there is none.
    ///
    /// # Errors
    ///
    /// Returns the errors of [`document`](Self::document) and
    /// [`SearchProfile::parse`].
    pub fn search_profile(
        &self,
        name: &str,
        limits: &RegexLimits,
    ) -> Result<Option<SearchProfile>, SearchProfileError> {
        self.document(DocumentKind::SearchProfile, name)?
            .map(|text| SearchProfile::parse(&text, limits))
            .transpose()
    }
}
