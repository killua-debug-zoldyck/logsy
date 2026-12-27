//! What the Metrics chart tab draws: its choice of sources, metrics and
//! range.

use std::collections::BTreeSet;

use logsy_analytics::MetricSpec;
use logsy_model::SourceId;
use logsy_parser::TimeRange;

/// The choice of a Metrics chart tab. It is not saved in a workspace, which
/// has no place for it yet (ADR 0021); Logsy says so when saving.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MetricsTab {
    /// The sources whose values are read; `None` for all.
    pub sources: Option<BTreeSet<SourceId>>,
    /// The metrics, one series each, as entered; nothing is read without
    /// one.
    pub series: Vec<MetricSpec>,
    /// The range to chart; `None` for the whole time of the events.
    pub range: Option<TimeRange>,
}
