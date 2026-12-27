//! What a tab of the timeline shows: its filters and its place.

use std::collections::BTreeSet;

use logsy_model::SourceId;
use logsy_parser::{SeverityFilter, TimeRange, UtcTimestamp};
use logsy_workspace::SavedTimelineView;

/// The filters and the place of a timeline tab. A saved investigation names
/// sources by their place among its sources, which changes when one is closed,
/// so the session keeps their identifiers.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TimelineTab {
    /// The sources whose events are shown; `None` for all.
    pub sources: Option<BTreeSet<SourceId>>,
    /// The time filter.
    pub time: Option<TimeRange>,
    /// The severity filter.
    pub severity: Option<SeverityFilter>,
    /// The text filter, as the text of a search profile.
    pub text: Option<String>,
    /// The time that was at the top of the list.
    pub at: Option<UtcTimestamp>,
}

impl TimelineTab {
    /// The tab of a saved one, in which the source at place `n` is `ids[n]`.
    pub(super) fn restored(saved: &SavedTimelineView, ids: &[SourceId]) -> Self {
        let sources = saved.sources.as_ref().map(|places| {
            let known = places.iter().filter_map(|place| ids.get(*place));
            known.copied().collect()
        });
        Self {
            sources,
            time: saved.time,
            severity: saved.severity,
            text: saved.text.clone(),
            at: saved.at,
        }
    }

    /// What is saved, when `ids` are the sources that are saved, in their
    /// order. Sources that are not among them are dropped.
    pub(super) fn saved(&self, ids: &[SourceId]) -> SavedTimelineView {
        // In the order of `ids`, so the places are ascending.
        let sources = self.sources.as_ref().map(|shown| {
            let places = ids.iter().enumerate();
            let places = places.filter(|(_, id)| shown.contains(id));
            places.map(|(place, _)| place).collect()
        });
        SavedTimelineView {
            sources,
            time: self.time,
            severity: self.severity,
            text: self.text.clone(),
            at: self.at,
        }
    }
}
