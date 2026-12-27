use std::path::{Path, PathBuf};

use logsy_io::{EncodingChoice, PathReach, ResetReason, SourceEvidence};
use logsy_model::{ByteOffset, FileGeneration, SourceId};
use logsy_parser::{
    ParserProfile, ProfileError, ProfileLimits, RegexLimits, SeverityFilter, SourceTimeZone,
    TimeRange, TimeZoneError, TimelineFilter, UtcTimestamp,
};

use crate::{SavedBookmark, SearchProfile, SearchProfileError};

/// Everything a workspace remembers of what was open. It holds no log
/// text and no compiled rule: profiles, zones and searches are kept as they
/// were written and validated when they are used, so that one this Logsy
/// refuses is a problem of its own source or tab only.
///
/// Sources are referred to by their place in [`sources`](Self::sources),
/// because the identifiers of a session mean nothing in the next one.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SavedInvestigation {
    /// The sources, in the order of the list.
    pub sources: Vec<SavedSource>,
    /// The open tabs, from the first.
    pub tabs: Vec<SavedTab>,
    /// The tab that was shown, if any.
    pub active_tab: Option<usize>,
    /// The bookmarks, ordered by source, generation and line, with the
    /// bookmark on a line before the one on the event that starts there.
    pub bookmarks: Vec<SavedBookmark>,
}

impl SavedInvestigation {
    /// The path of each source and what opening it would reach, in the order
    /// of the sources. Show them before opening any: a workspace from someone
    /// else can name a server of theirs, and Windows would sign in there with
    /// the user's credentials.
    pub fn paths(&self) -> impl Iterator<Item = (&Path, PathReach)> {
        self.sources
            .iter()
            .map(|source| (source.path.as_path(), PathReach::of(&source.path)))
    }
}

/// A source as it was open.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SavedSource {
    /// The full path it was opened from.
    pub path: PathBuf,
    /// The name shown for it.
    pub label: String,
    /// How its encoding was chosen.
    pub encoding: EncodingChoice,
    /// The text of its parser profile, as it was used: a saved profile of the
    /// same name can have changed since.
    pub profile: Option<String>,
    /// The time zone the user chose for it, over the profile's.
    pub time_zone: Option<String>,
    /// The year that its year-less timestamps start in.
    pub reference_year: Option<i32>,
    /// Its file generation. Positions in the investigation name generations
    /// of this count.
    pub generation: FileGeneration,
    /// What is known of its file, to recognise it. `None` if the file could
    /// not be read when the investigation was saved.
    pub evidence: Option<SourceEvidence>,
}

impl SavedSource {
    /// Its parser profile, validated now.
    ///
    /// # Errors
    ///
    /// Returns the [`ProfileError`] of a profile that this Logsy refuses.
    pub fn parser_profile(
        &self,
        limits: &ProfileLimits,
    ) -> Result<Option<ParserProfile>, ProfileError> {
        let text = self.profile.as_ref();
        text.map(|text| ParserProfile::parse(text, limits))
            .transpose()
    }

    /// Its time zone, resolved now.
    ///
    /// # Errors
    ///
    /// Returns the [`TimeZoneError`] of a name that this Logsy does not know.
    pub fn source_time_zone(&self) -> Result<Option<SourceTimeZone>, TimeZoneError> {
        let name = self.time_zone.as_ref();
        name.map(|name| SourceTimeZone::from_name(name)).transpose()
    }
}

/// One open tab.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SavedTab {
    /// The raw lines of one source.
    Source {
        /// The source's place in [`SavedInvestigation::sources`].
        source: usize,
        /// What the tab showed.
        view: SavedSourceView,
    },
    /// The unified timeline.
    Timeline(SavedTimelineView),
}

/// What a tab of raw lines showed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SavedSourceView {
    /// Where it was paused; `None` if it followed the newest line.
    pub paused: Option<SavedPause>,
    /// The selected text, if any.
    pub selection: Option<SavedSelection>,
}

/// A paused view of raw lines.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SavedPause {
    /// The line it stayed at; `None` if the source had no lines.
    pub anchor: Option<SavedPosition>,
    /// Why the anchor was stale already, if it was.
    pub stale: Option<ResetReason>,
    /// The lines that were there when it was paused, to count the new ones.
    pub lines_before: u64,
}

/// The start of a line in one file generation of a tab's source.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SavedPosition {
    /// The file generation.
    pub generation: FileGeneration,
    /// The line's number.
    pub line: u64,
    /// Its first byte.
    pub offset: ByteOffset,
}

/// Selected text of one file generation of a tab's source.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SavedSelection {
    /// The file generation.
    pub generation: FileGeneration,
    /// The end where the selection began.
    pub anchor: ByteOffset,
    /// The end that moved.
    pub active: ByteOffset,
}

/// What a tab of the timeline showed.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SavedTimelineView {
    /// The sources that were shown, by their place, in ascending order;
    /// `None` for all.
    pub sources: Option<Vec<usize>>,
    /// The time filter.
    pub time: Option<TimeRange>,
    /// The severity filter.
    pub severity: Option<SeverityFilter>,
    /// The text filter, as the text of a search profile.
    pub text: Option<String>,
    /// The time that was at the top of the list.
    pub at: Option<UtcTimestamp>,
}

impl SavedTimelineView {
    /// The filter for this session, in which the source at place `n` is
    /// `ids[n]`.
    ///
    /// # Errors
    ///
    /// Returns the [`SearchProfileError`] of a text filter that this Logsy
    /// refuses or that does not compile within `limits`.
    pub fn filter(
        &self,
        ids: &[SourceId],
        limits: &RegexLimits,
    ) -> Result<TimelineFilter, SearchProfileError> {
        let text = self.text.as_ref();
        let text = text.map(|text| SearchProfile::parse(text, limits));
        Ok(TimelineFilter {
            sources: self.sources.as_ref().map(|shown| {
                let known = shown.iter().filter_map(|place| ids.get(*place));
                known.copied().collect()
            }),
            time: self.time,
            severity: self.severity,
            text: text.transpose()?.map(|profile| profile.query().clone()),
        })
    }
}
