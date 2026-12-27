use logsy_io::ResetReason;
use logsy_model::{FileGeneration, SourceId};
use logsy_workspace::SavedSourceView;

use super::{MetricsTab, TimelineTab};
use crate::{FollowView, Selection, restored_selection, saved_source_view};

/// Identifies a tab while the session lasts. It is never used again.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TabId(u64);

impl TabId {
    pub(super) const fn from_raw(raw: u64) -> Self {
        Self(raw)
    }

    /// Returns the raw identifier.
    pub const fn get(self) -> u64 {
        self.0
    }
}

/// One tab. A saved investigation knows every kind but the Events chart.
#[derive(Clone, Debug)]
pub struct Tab {
    pub(super) id: TabId,
    pub(super) content: TabContent,
}

/// What a tab shows.
#[derive(Clone, Debug)]
pub enum TabContent {
    /// The raw lines of one source.
    Source(SourceTab),
    /// The unified timeline of the open sources.
    Timeline(TimelineTab),
    /// The Metrics chart: numeric values of the logs over time.
    Metrics(MetricsTab),
}

/// A tab of raw lines. Several can show one source, each at its own place.
#[derive(Clone, Debug)]
pub struct SourceTab {
    pub(super) source: SourceId,
    pub(super) place: TabPlace,
}

/// Where a tab of raw lines is.
#[derive(Clone, Copy, Debug)]
pub enum TabPlace {
    /// The source is not open: what to show once it is.
    Pending(SavedSourceView),
    /// The source is open.
    Ready {
        /// Whether the tab follows the newest line or is paused, and where.
        follow: FollowView,
        /// The selected text, if any.
        selection: Option<Selection>,
    },
}

impl Tab {
    /// The tab.
    pub fn id(&self) -> TabId {
        self.id
    }

    /// What it shows.
    pub fn content(&self) -> &TabContent {
        &self.content
    }

    /// The source whose raw lines it shows, if it shows one.
    pub fn source(&self) -> Option<SourceId> {
        match &self.content {
            TabContent::Source(tab) => Some(tab.source),
            TabContent::Timeline(_) | TabContent::Metrics(_) => None,
        }
    }
}

impl SourceTab {
    /// A tab that shows `source` as `view` says, once it is open.
    pub(super) fn pending(source: SourceId, view: SavedSourceView) -> Self {
        Self {
            source,
            place: TabPlace::Pending(view),
        }
    }

    /// The source it shows.
    pub fn source(&self) -> SourceId {
        self.source
    }

    /// Where it is.
    pub fn place(&self) -> &TabPlace {
        &self.place
    }

    /// Where it is, to pause, resume and select.
    pub fn place_mut(&mut self) -> &mut TabPlace {
        &mut self.place
    }

    /// What it shows, so that it can be brought back.
    pub(super) fn saved(&self) -> SavedSourceView {
        match &self.place {
            TabPlace::Pending(view) => *view,
            TabPlace::Ready { follow, selection } => saved_source_view(follow, selection.as_ref()),
        }
    }

    /// The source is open at `generation`. `changed` says why its file is not
    /// the one the tab showed, if it is not; places in it are stale then.
    pub(super) fn source_opened(
        &mut self,
        generation: FileGeneration,
        changed: Option<ResetReason>,
    ) {
        if let TabPlace::Pending(view) = &self.place {
            self.place = TabPlace::Ready {
                follow: FollowView::restored(self.source, generation, view, changed),
                selection: restored_selection(view, self.source),
            };
        }
    }
}
