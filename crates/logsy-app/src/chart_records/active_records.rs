//! The records behind the part of a chart that the user chose: how far
//! finding them is, the records, their texts, and how their sources changed
//! since the chart was made.

use std::collections::BTreeMap;

use logsy_analytics::{Contributors, ContributorsNotice};
use logsy_model::{EventRef, SourceId};
use logsy_parser::TimeRange;

use crate::list_texts::ListTexts;
use crate::{FailedSource, Freshness, LineStart, SourceRead};

/// How far finding the records is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RecordsStage {
    /// A task reads the chart's sources again.
    Finding,
    /// Exactly the records that the chart counts.
    Found,
    /// These sources changed since the chart was made, each with how, so
    /// that its records cannot be told any more. None are listed.
    Changed(Vec<FailedSource>),
    /// Another number of records was found than the chart counts. None are
    /// listed, because they would not be the chart's.
    CountDiffers {
        /// The chart's number.
        expected: u64,
        /// The number found.
        found: u64,
    },
    /// The user stopped it.
    Cancelled,
    /// They could not be looked for.
    Failed(String),
}

/// The records behind part of a chart.
#[derive(Debug)]
pub struct ChartRecords {
    pub(crate) stage: RecordsStage,
    of: String,
    time: TimeRange,
    expected: u64,
    pub(crate) found: Contributors,
    /// The sources the part counts, as the chart read them.
    pub(crate) read: Vec<SourceRead>,
    pub(crate) freshness: BTreeMap<SourceId, Freshness>,
    pub(crate) texts: ListTexts<usize, LineStart>,
}

impl ChartRecords {
    /// The records of `time` of the chart's `of`, which counts `expected`,
    /// from the sources `read`; being found.
    pub(crate) fn finding(
        of: String,
        time: TimeRange,
        expected: u64,
        read: Vec<SourceRead>,
    ) -> Self {
        Self {
            stage: RecordsStage::Finding,
            of,
            time,
            expected,
            found: Contributors::default(),
            read,
            freshness: BTreeMap::new(),
            texts: ListTexts::default(),
        }
    }

    /// How far it is.
    pub fn stage(&self) -> &RecordsStage {
        &self.stage
    }

    /// What of the chart: `Events`, or the name of a metric.
    pub fn of(&self) -> &str {
        &self.of
    }

    /// The time of the part.
    pub fn time(&self) -> TimeRange {
        self.time
    }

    /// The chart's number for the part.
    pub fn expected(&self) -> u64 {
        self.expected
    }

    /// The records, by source, then in file order: the first ones if there
    /// are more than the cap; none unless they were found.
    pub fn records(&self) -> &[EventRef] {
        &self.found.records
    }

    /// How many records there are in all; 0 unless they were found.
    pub fn total(&self) -> u64 {
        self.found.total
    }

    /// The notice to show if the list is cut at the cap.
    pub fn notice(&self) -> Option<ContributorsNotice> {
        self.found.notice()
    }

    /// The start of the first line of record `index`, or why it cannot be
    /// read; `None` until it was read.
    pub fn text(&self, index: usize) -> Option<&Result<LineStart, String>> {
        self.texts.get(&index)
    }

    /// The name of `source`, as the chart has it.
    pub fn source_label(&self, source: SourceId) -> &str {
        let read = self.read.iter().find(|read| read.source == source);
        read.map_or("", |read| read.label.as_str())
    }

    /// How `source` changed since the chart read it.
    pub fn freshness(&self, source: SourceId) -> Freshness {
        let changed = self.freshness.get(&source);
        changed.copied().unwrap_or(Freshness::Unchanged)
    }
}
