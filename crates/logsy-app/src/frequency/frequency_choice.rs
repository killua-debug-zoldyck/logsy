//! What the Events chart counts: its choice of sources, query, range and
//! the field whose top occurrences are counted.

use std::collections::BTreeSet;

use logsy_model::SourceId;
use logsy_parser::TimeRange;

use crate::SearchInput;

/// What the Events chart counts, for the session. It is not saved in a
/// workspace, which has no place for it yet (ADR 0021); Logsy says so when
/// saving while the chart is shown.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FrequencyChoice {
    /// The sources whose events are counted; `None` for all.
    pub sources: Option<BTreeSet<SourceId>>,
    /// The query to count matches of, as entered; none if `None` or empty.
    pub query: Option<SearchInput>,
    /// The range to count in; `None` for the whole time of the events.
    pub range: Option<TimeRange>,
    /// The field whose top occurrences are counted too, as entered;
    /// none if `None` or blank.
    pub top_field: Option<String>,
}
