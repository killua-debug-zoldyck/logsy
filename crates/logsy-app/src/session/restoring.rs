use std::collections::BTreeSet;
use std::sync::Arc;

use logsy_model::CancellationToken;
use logsy_workspace::{SavedInvestigation, SavedSourceView, SavedTab};

use super::session_source::{Origin, SessionSource};
use super::waiting_jobs::Waiting;
use crate::{Session, SessionError, SourceTab, TabContent, TimelineTab, restore_bookmarks};

impl Session {
    /// Opens everything in `saved`, in an empty session. Each source is opened
    /// by a task of its own, so one that is missing affects only its tabs.
    ///
    /// **Ask the user first:** `SavedInvestigation::paths` lists the paths and
    /// flags the ones on a network, where opening makes Windows sign in.
    ///
    /// A source without a tab gets one, because every source has one. A
    /// timeline keeps its filters. Bookmarks are *unverified* until their
    /// source is open.
    ///
    /// # Errors
    ///
    /// Returns [`SessionError::NotEmpty`] if a tab is open and
    /// [`SessionError::TooManyTabs`] if there are more tabs than allowed.
    pub fn restore(&mut self, saved: SavedInvestigation) -> Result<(), SessionError> {
        self.restore_inner(saved, false)
    }

    pub(crate) fn replace_investigation(
        &mut self,
        saved: SavedInvestigation,
    ) -> Result<(), SessionError> {
        self.restore_inner(saved, true)
    }

    fn restore_inner(
        &mut self,
        saved: SavedInvestigation,
        replace: bool,
    ) -> Result<(), SessionError> {
        if !replace && !self.tabs.is_empty() {
            return Err(SessionError::NotEmpty);
        }
        let shown: BTreeSet<usize> = saved.tabs.iter().filter_map(source_of).collect();
        let without_tab = (0..saved.sources.len()).filter(|place| !shown.contains(place));
        let without_tab: Vec<usize> = without_tab.collect();
        let max = self.limit.get();
        if saved.tabs.len() + without_tab.len() > max {
            return Err(SessionError::TooManyTabs { max });
        }
        if replace {
            // Keep ID counters monotonic so late answers cannot refer to new tabs.
            for source in self.sources.drain(..) {
                self.jobs.abandon(source.id);
            }
            self.waiting.clear();
            self.tabs.clear();
            self.closed = super::closed_tabs::ClosedTabs::new(max);
            self.history = Default::default();
            self.bookmarks = Default::default();
            self.folder_reports.clear();
        }

        let saved = Arc::new(saved);
        let mut ids = Vec::with_capacity(saved.sources.len());
        for (place, source) in saved.sources.iter().enumerate() {
            let id = self.new_source_id();
            let origin = Origin::Saved {
                investigation: Arc::clone(&saved),
                place,
            };
            // Without the file nothing is read, so neither can fail.
            let unverified = restore_bookmarks(&saved, place, id, None, &CancellationToken::new());
            let unverified = unverified.ok().flatten().unwrap_or_default();
            let _ = self
                .bookmarks
                .restore_source(id, source.generation, unverified);
            let source = SessionSource::opening(id, source.path.clone(), source.encoding, origin);
            self.sources.push(source);
            self.waiting.push_back((id, Waiting::Open));
            ids.push(id);
        }
        for tab in &saved.tabs {
            let content = match tab {
                SavedTab::Source { source, view } => match ids.get(*source) {
                    Some(id) => TabContent::Source(SourceTab::pending(*id, *view)),
                    // Refused when an investigation is loaded.
                    None => continue,
                },
                SavedTab::Timeline(view) => TabContent::Timeline(TimelineTab::restored(view, &ids)),
            };
            self.insert_tab(self.tabs.len(), content);
        }
        for id in without_tab.iter().filter_map(|place| ids.get(*place)) {
            let tab = SourceTab::pending(*id, SavedSourceView::default());
            self.insert_tab(self.tabs.len(), TabContent::Source(tab));
        }
        let active = saved.active_tab.and_then(|active| self.tabs.get(active));
        self.active = active.or(self.tabs.first()).map(|tab| tab.id);
        self.start_waiting();
        Ok(())
    }
}

fn source_of(tab: &SavedTab) -> Option<usize> {
    match tab {
        SavedTab::Source { source, .. } => Some(*source),
        SavedTab::Timeline(_) => None,
    }
}
