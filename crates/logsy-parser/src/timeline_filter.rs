use std::collections::BTreeSet;

use logsy_model::SourceId;

use crate::{EventText, Query, Severity, SeverityFilter, TimeRange, UtcTimestamp};

/// Which events a timeline shows. A filter that is `None` hides nothing.
#[derive(Clone, Debug, Default)]
pub struct TimelineFilter {
    /// Only these sources.
    pub sources: Option<BTreeSet<SourceId>>,
    /// Only events in this stretch of time. An event without a time is in
    /// none.
    pub time: Option<TimeRange>,
    /// Only these severities.
    pub severity: Option<SeverityFilter>,
    /// Only events with a line that this search finds.
    pub text: Option<Query>,
}

/// The filter that hides an event: the first one that does, in this order, so
/// that each hidden event is counted once and the search, the most expensive,
/// runs last.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum HiddenBy {
    Source,
    Time,
    Severity,
    Text,
}

impl TimelineFilter {
    pub(crate) fn hides(
        &self,
        event: &EventText<'_>,
        time: Option<UtcTimestamp>,
        severity: Option<Severity>,
    ) -> Option<HiddenBy> {
        let source = event.event().provenance().source();
        if self
            .sources
            .as_ref()
            .is_some_and(|shown| !shown.contains(&source))
        {
            return Some(HiddenBy::Source);
        }
        let in_range = |range: TimeRange| time.is_some_and(|time| range.contains(time));
        if self.time.is_some_and(|range| !in_range(range)) {
            return Some(HiddenBy::Time);
        }
        if self.severity.is_some_and(|shown| !shown.allows(severity)) {
            return Some(HiddenBy::Severity);
        }
        if self
            .text
            .as_ref()
            .is_some_and(|query| !event.matches(query))
        {
            return Some(HiddenBy::Text);
        }
        None
    }
}
