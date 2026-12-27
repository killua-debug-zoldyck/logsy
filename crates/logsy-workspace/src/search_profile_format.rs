//! The text format of search profiles, documented in
//! `docs/how-it-works/file-formats.html`, "Search profiles".

use logsy_document::{DocumentWriter, SCHEMA_VERSION_KEY, Section, read_document};
use logsy_search::RegexLimits;

use crate::pattern_format::{read_pattern, write_pattern};
use crate::search_profile::{EXCLUDE, INCLUDE, Place};
use crate::{
    MAX_SEARCH_PROFILE_LEN, PatternSpec, SEARCH_PROFILE_SCHEMA_VERSION, SearchProfile,
    SearchProfileError, SearchProfileProblem,
};

const NAME: &str = "name";

pub(crate) fn parse_search_profile(
    text: &str,
    limits: &RegexLimits,
) -> Result<SearchProfile, SearchProfileError> {
    read_document(
        text,
        MAX_SEARCH_PROFILE_LEN,
        SEARCH_PROFILE_SCHEMA_VERSION,
        |root| map_profile(root, limits),
    )
}

fn map_profile(
    root: &Section<'_, '_>,
    limits: &RegexLimits,
) -> Result<SearchProfile, SearchProfileError> {
    root.reject_unknown_keys(&[SCHEMA_VERSION_KEY, NAME, INCLUDE, EXCLUDE])?;
    let name = root.required_string(NAME)?;
    let (include, include_span) = root.tables(INCLUDE)?;
    let (exclude, _) = root.tables(EXCLUDE)?;
    let locate = |place| match place {
        Place::Name => root.locate(NAME, Some(name.span.clone())),
        Place::Include => root.locate(INCLUDE, include_span.clone()),
        Place::Pattern { list, index, key } => {
            let sections = if list == INCLUDE { &include } else { &exclude };
            match sections.get(index) {
                Some(section) => section.locate(key, section.value_span(key)),
                None => root.locate(list, None),
            }
        }
    };
    SearchProfile::checked(
        name.value,
        map_patterns(&include)?,
        map_patterns(&exclude)?,
        limits,
        locate,
    )
}

fn map_patterns(sections: &[Section<'_, '_>]) -> Result<Vec<PatternSpec>, SearchProfileError> {
    sections
        .iter()
        .map(|section| read_pattern(section, &[], SearchProfileProblem::NotOnePattern))
        .collect()
}

pub(crate) fn write_search_profile(profile: &SearchProfile) -> String {
    let mut document = DocumentWriter::new(SEARCH_PROFILE_SCHEMA_VERSION);
    document.string(NAME, profile.name());
    for (list, patterns) in [(INCLUDE, profile.include()), (EXCLUDE, profile.exclude())] {
        for pattern in patterns {
            document.array_item(list);
            write_pattern(&mut document, pattern);
        }
    }
    document.finish()
}
