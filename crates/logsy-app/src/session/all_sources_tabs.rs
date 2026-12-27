//! The tabs that show all sources at once, the timeline and the Metrics
//! chart: opening the one there is, and changing what it shows.

use crate::{MetricsTab, Session, SessionError, TabContent, TabId, TimelineTab};

impl Session {
    /// Shows the first timeline tab, after adding one at the end if there is
    /// none.
    ///
    /// # Errors
    ///
    /// Returns [`SessionError::TooManyTabs`] if one would have to be added at
    /// the limit.
    pub fn open_timeline(&mut self) -> Result<TabId, SessionError> {
        self.open_one(
            |content| matches!(content, TabContent::Timeline(_)),
            || TabContent::Timeline(TimelineTab::default()),
        )
    }

    /// Shows the Metrics chart tab, after adding one at the end if there is
    /// none. There is at most one.
    ///
    /// # Errors
    ///
    /// Returns [`SessionError::TooManyTabs`] if one would have to be added at
    /// the limit.
    pub fn open_metrics(&mut self) -> Result<TabId, SessionError> {
        self.open_one(
            |content| matches!(content, TabContent::Metrics(_)),
            || TabContent::Metrics(MetricsTab::default()),
        )
    }

    /// Shows the first tab whose content `is_one`, after adding `new` at the
    /// end if there is none.
    fn open_one(
        &mut self,
        is_one: impl Fn(&TabContent) -> bool,
        new: impl FnOnce() -> TabContent,
    ) -> Result<TabId, SessionError> {
        let there = self.tabs.iter().find(|tab| is_one(&tab.content));
        let tab = if let Some(tab) = there {
            tab.id
        } else {
            self.check_room(1)?;
            self.insert_tab(self.tabs.len(), new())
        };
        self.active = Some(tab);
        Ok(tab)
    }

    /// The filters of a timeline tab, to change them.
    pub(crate) fn timeline_tab_mut(&mut self, tab: TabId) -> Option<&mut TimelineTab> {
        let tab = self.tabs.iter_mut().find(|open| open.id == tab)?;
        match &mut tab.content {
            TabContent::Timeline(timeline) => Some(timeline),
            TabContent::Source(_) | TabContent::Metrics(_) => None,
        }
    }

    /// The choice of a Metrics chart tab, to change it.
    pub(crate) fn metrics_tab_mut(&mut self, tab: TabId) -> Option<&mut MetricsTab> {
        let tab = self.tabs.iter_mut().find(|open| open.id == tab)?;
        match &mut tab.content {
            TabContent::Metrics(choice) => Some(choice),
            TabContent::Source(_) | TabContent::Timeline(_) => None,
        }
    }
}
