//! The timeline of the timeline tab: how far building it is, what it holds
//! and how its sources changed since.

use std::collections::{BTreeMap, BTreeSet};

use logsy_model::SourceId;
use logsy_parser::Timeline;

use super::Moment;
use crate::list_texts::ListTexts;
use crate::{Freshness, LeftOutSource, LineStart, Progress, SourceRead, TabId};

/// How far the timeline is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TimelineStage {
    /// Not built: its tab was not shown, sources are still being opened, or
    /// no source has a profile.
    Waiting,
    /// A task reads the sources.
    Building,
    /// It is there.
    Built,
    /// The user stopped it. It is not started again by itself.
    Cancelled,
    /// It could not be built.
    Failed(String),
}

/// A built timeline with what it was built from. It holds no file.
#[derive(Debug)]
pub(crate) struct BuiltTimeline {
    pub(crate) timeline: Timeline,
    pub(crate) left_out: Vec<LeftOutSource>,
    pub(crate) read: Vec<SourceRead>,
    /// The sources that the source filter keeps, if one was on.
    pub(crate) source_filter: Option<BTreeSet<SourceId>>,
    /// Whether another filter was on, so that events of a shown source may be
    /// hidden.
    pub(crate) is_filtered: bool,
}

/// The timeline of one tab.
#[derive(Debug)]
pub struct ActiveTimeline {
    pub(crate) tab: TabId,
    pub(crate) stage: TimelineStage,
    pub(crate) progress: Progress,
    pub(crate) built: Option<BuiltTimeline>,
    pub(crate) freshness: BTreeMap<SourceId, Freshness>,
    pub(crate) texts: ListTexts<usize, LineStart>,
    /// The moment that was shown in the other sources last.
    pub(crate) moment: Option<Moment>,
    /// How many timelines were built for the tab.
    pub(crate) builds: u64,
}

impl ActiveTimeline {
    pub(crate) fn new(tab: TabId) -> Self {
        Self {
            tab,
            stage: TimelineStage::Waiting,
            progress: Progress {
                completed: 0,
                total: None,
            },
            built: None,
            freshness: BTreeMap::new(),
            texts: ListTexts::default(),
            moment: None,
            builds: 0,
        }
    }

    /// Its tab.
    pub fn tab(&self) -> TabId {
        self.tab
    }

    /// How far it is.
    pub fn stage(&self) -> &TimelineStage {
        &self.stage
    }

    /// The bytes read and to read, while and after it is built.
    pub fn progress(&self) -> Progress {
        self.progress
    }

    /// The timeline, once it is built.
    pub fn timeline(&self) -> Option<&Timeline> {
        self.built.as_ref().map(|built| &built.timeline)
    }

    /// The number of the built timeline, which is another one for each.
    pub(crate) fn build_number(&self) -> u64 {
        self.builds
    }

    /// The sources that were read, as they were then.
    pub(crate) fn read_sources(&self) -> &[SourceRead] {
        self.built
            .as_ref()
            .map_or(&[], |built| built.read.as_slice())
    }

    /// The sources that were not read.
    pub fn left_out(&self) -> &[LeftOutSource] {
        self.built
            .as_ref()
            .map_or(&[], |built| built.left_out.as_slice())
    }

    /// The first line of row `index`, or why it cannot be read. `None` until
    /// a task has read it, and for a row of a file that is not open any more.
    pub fn text(&self, index: usize) -> Option<&Result<LineStart, String>> {
        self.texts.get(&index)
    }

    /// Whether a task reads texts of rows.
    pub fn is_reading_texts(&self) -> bool {
        self.texts.is_waiting()
    }

    /// What showing a moment of this timeline in the other sources did last,
    /// until it is built again
    /// ([`Workbench::show_moment`](crate::Workbench::show_moment)).
    pub fn moment(&self) -> Option<&Moment> {
        self.moment.as_ref()
    }

    /// How `source` changed since the timeline was built.
    pub fn freshness(&self, source: SourceId) -> Freshness {
        let changed = self.freshness.get(&source);
        changed.copied().unwrap_or(Freshness::Unchanged)
    }
}
