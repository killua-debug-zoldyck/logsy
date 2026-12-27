use std::collections::VecDeque;

use logsy_workspace::SavedSourceView;

use super::session_source::SessionSource;
use super::{MetricsTab, TimelineTab};

/// A tab that was closed, with what it takes to bring it back.
#[derive(Debug)]
pub(super) struct ClosedTab {
    /// Its place among the tabs.
    pub(super) index: usize,
    pub(super) content: ClosedContent,
}

#[derive(Debug)]
pub(super) enum ClosedContent {
    Source {
        /// The source as it was. Its file is not kept open by this.
        /// Boxed, being far larger than the other kind.
        source: Box<SessionSource>,
        view: SavedSourceView,
    },
    Timeline(TimelineTab),
    Metrics(MetricsTab),
}

/// The tabs closed last, at most `max`; older ones are forgotten.
#[derive(Debug)]
pub(super) struct ClosedTabs {
    max: usize,
    tabs: VecDeque<ClosedTab>,
}

impl ClosedTabs {
    pub(super) fn new(max: usize) -> Self {
        Self {
            max,
            tabs: VecDeque::new(),
        }
    }

    pub(super) fn push(&mut self, tab: ClosedTab) {
        if self.tabs.len() == self.max {
            self.tabs.pop_front();
        }
        self.tabs.push_back(tab);
    }

    pub(super) fn pop(&mut self) -> Option<ClosedTab> {
        self.tabs.pop_back()
    }

    pub(super) fn is_empty(&self) -> bool {
        self.tabs.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_oldest_tab_is_forgotten_beyond_the_limit() {
        let mut closed = ClosedTabs::new(2);
        for index in 0..4 {
            let content = ClosedContent::Timeline(TimelineTab::default());
            closed.push(ClosedTab { index, content });
        }
        let left: Vec<_> = std::iter::from_fn(|| closed.pop()).collect();
        let left: Vec<_> = left.iter().map(|tab| tab.index).collect();
        assert_eq!(left, [3, 2]);
        assert!(closed.is_empty());
    }
}
