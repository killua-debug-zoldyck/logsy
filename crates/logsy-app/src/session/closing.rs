use logsy_model::SourceId;
use logsy_workspace::SavedSourceView;

use super::closed_tabs::{ClosedContent, ClosedTab};
use super::session_source::{Origin, SessionSource};
use super::waiting_jobs::Waiting;
use crate::{Session, SessionError, SourceStage, SourceTab, TabContent, TabId};

impl Session {
    /// Closes `tab` and shows its right neighbour, or the left one if it was
    /// the last. If no other tab shows its source, that is closed too: what
    /// is opening it is cancelled, and a task remembers what the file was
    /// ([`SessionHistory`](crate::SessionHistory)).
    ///
    /// If that task fails, or Logsy closes before it ends, the file counts as
    /// another one when it is opened again: places and bookmarks in it are
    /// stale then, never wrong.
    pub fn close(&mut self, tab: TabId) {
        let Some(index) = self.index_of(tab) else {
            return;
        };
        let removed = self.tabs.remove(index);
        if self.active == Some(tab) {
            let neighbour = self.tabs.get(index).or(self.tabs.last());
            self.active = neighbour.map(|tab| tab.id);
        }
        let content = match removed.content {
            TabContent::Timeline(view) => ClosedContent::Timeline(view),
            TabContent::Metrics(choice) => ClosedContent::Metrics(choice),
            TabContent::Source(tab) => {
                let view = tab.saved();
                let Some(mut source) = self.source(tab.source).cloned() else {
                    return;
                };
                if !self
                    .tabs
                    .iter()
                    .any(|other| other.source() == Some(source.id))
                {
                    self.close_source(source.id);
                }
                // Without its file: a closed tab keeps no file open.
                source.stage = SourceStage::Opening;
                ClosedContent::Source {
                    source: Box::new(source),
                    view,
                }
            }
        };
        self.closed.push(ClosedTab { index, content });
        self.start_waiting();
    }

    /// Brings back the tab closed last, at its old place and showing what it
    /// showed, and shows it. `Ok(None)` if no tab was closed.
    ///
    /// # Errors
    ///
    /// Returns [`SessionError::TooManyTabs`] at the limit.
    pub fn reopen_closed(&mut self) -> Result<Option<TabId>, SessionError> {
        self.check_room(1)?;
        let Some(closed) = self.closed.pop() else {
            return Ok(None);
        };
        let index = closed.index.min(self.tabs.len());
        let tab = match closed.content {
            ClosedContent::Timeline(view) => self.insert_tab(index, TabContent::Timeline(view)),
            ClosedContent::Metrics(choice) => self.insert_tab(index, TabContent::Metrics(choice)),
            ClosedContent::Source { source, view } => self.reopen_source_tab(index, *source, view),
        };
        self.active = Some(tab);
        self.start_waiting();
        Ok(Some(tab))
    }

    fn reopen_source_tab(
        &mut self,
        index: usize,
        mut source: SessionSource,
        view: SavedSourceView,
    ) -> TabId {
        if self.source(source.id).is_some() {
            let tab = SourceTab::pending(source.id, view);
            let id = self.insert_tab(index, TabContent::Source(tab));
            self.show_if_open(source.id);
            return id;
        }
        if self.history.entry(source.id).is_some() {
            source.origin = Origin::History;
        } else if matches!(source.origin, Origin::History) {
            // The history forgot it, and with it what its places refer to.
            source.id = self.new_source_id();
            source.origin = Origin::New;
            return self.add_source(source, index, SavedSourceView::default());
        }
        self.add_source(source, index, view)
    }

    fn close_source(&mut self, source: SourceId) {
        let Some(index) = self.sources.iter().position(|open| open.id == source) else {
            return;
        };
        let closed = self.sources.remove(index);
        self.jobs.abandon(source);
        if let SourceStage::Open(file) = closed.stage
            && self.history.closed(source, file.generation).is_ok()
        {
            let evidence = Waiting::Evidence {
                path: closed.path,
                reader: file.reader,
            };
            self.waiting.push_back((source, evidence));
        }
    }
}
