//! The filters that the user applies to the timeline.

use std::collections::BTreeSet;

use logsy_model::SourceId;
use logsy_parser::{SeverityFilter, TimeRange};

use crate::SearchInput;

/// The filters to apply. A filter that is `None` hides nothing.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TimelineFilterChange {
    /// Only these sources.
    pub sources: Option<BTreeSet<SourceId>>,
    /// Only this stretch of time.
    pub time: Option<TimeRange>,
    /// Only these severities.
    pub severity: Option<SeverityFilter>,
    /// What happens to the text filter.
    pub text: TextChange,
}

/// What happens to the text filter.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum TextChange {
    /// The one that is set stays, also one that the input cannot show.
    #[default]
    Keep,
    /// No text filter.
    Clear,
    /// Only events with a line that has this. An empty text is no filter.
    Set(SearchInput),
}
