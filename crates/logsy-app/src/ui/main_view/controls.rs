use eframe::egui::{Ui, ViewportCommand};

use super::{Action, ListKind, MainView, Step};
use crate::ui::tab_bar::{TabAction, draw_tabs};

impl MainView {
    /// Whether the user asked for the user guide since this was last called.
    /// The window opens it outside itself, in the default browser.
    pub fn take_guide_request(&mut self) -> bool {
        std::mem::take(&mut self.guide_asked)
    }

    /// Does what `action` asks, whether its keys were pressed or it was chosen
    /// in a menu. One that cannot run now does nothing, or says why.
    pub(super) fn act(&mut self, ui: &Ui, action: Action) {
        let log_shown = self.workbench.view().is_some();
        let session = self.workbench.session_mut();
        let at = |step: isize| {
            let tabs = session.tabs();
            let active = session.active()?;
            let index = tabs.iter().position(|tab| tab.id() == active)?;
            let next = (index as isize + step).rem_euclid(tabs.len() as isize);
            tabs.get(next as usize).map(|tab| tab.id())
        };
        match action {
            // The workspace's row asks for the path.
            Action::SaveWorkspace | Action::OpenWorkspace | Action::SaveAs => {}
            Action::EnterPath => self.open_path.open(),
            Action::OpenFolder => self.folder.open(self.workbench.session()),
            Action::Exit => ui.ctx().send_viewport_cmd(ViewportCommand::Close),
            Action::Copy => {
                let selection = self.workbench.view().and_then(|view| view.selection());
                if let Some(selection) = selection.filter(|one| !one.is_empty()) {
                    self.workbench.copy(selection);
                }
            }
            Action::GoTo | Action::Find | Action::NextMatch | Action::PreviousMatch
                if !log_shown => {}
            Action::GoTo => self.go_to.open(),
            Action::Find => self.search.focus(),
            Action::NextMatch | Action::PreviousMatch => {
                let way = if action == Action::NextMatch {
                    Step::Next
                } else {
                    Step::Previous
                };
                self.search.step(&mut self.workbench, way);
            }
            Action::Bookmarks => {
                let list = ListKind::Bookmarks;
                self.lists.show(list, &self.workbench, &mut self.recent);
            }
            Action::RecentFiles => {
                let list = ListKind::RecentFiles;
                self.lists.show(list, &self.workbench, &mut self.recent);
            }
            Action::ExportEvidence => self.evidence.open(),
            Action::Timeline => self.show_timeline(),
            Action::Events => self.show_events(),
            Action::HideEvents => self.workbench.hide_frequency(),
            Action::Metrics => self.show_metrics(),
            Action::Moment => self.show_moment(),
            Action::SourceReading => self.reading.open(&self.workbench),
            Action::SourcesSidebar => self.sidebar.toggle(),
            Action::Highlights => self.highlights.open(&self.workbench),
            Action::ReaderSettings => self.reader.open(),
            Action::KeyboardShortcuts => self.keys.open(),
            Action::UserGuide => self.guide_asked = true,
            Action::ToggleBookmark => self.workbench.toggle_marked_line(),
            Action::NextBookmark => self.workbench.step_bookmark(Step::Next),
            Action::PreviousBookmark => self.workbench.step_bookmark(Step::Previous),
            Action::NextTab | Action::PreviousTab => {
                let step = if action == Action::NextTab { 1 } else { -1 };
                if let Some(tab) = at(step) {
                    session.activate(tab);
                }
            }
            Action::CloseTab => {
                if let Some(tab) = session.active() {
                    session.close(tab);
                }
            }
            Action::ReopenTab => {
                if let Err(error) = session.reopen_closed() {
                    self.notices.add(error.to_string());
                }
            }
        }
    }

    /// Draws the tabs, no wider than `room`.
    pub(super) fn draw_tabs(&mut self, ui: &mut Ui, room: f32) {
        let active = self.workbench.session().active();
        let follow = active != self.shown;
        self.shown = active;
        let session = self.workbench.session();
        let action = draw_tabs(ui, &self.palette, session, follow, room);
        if let Some(action) = action {
            let session = self.workbench.session_mut();
            match action {
                TabAction::Show(tab) => session.activate(tab),
                TabAction::Close(tab) => session.close(tab),
            }
            // The log below shows the old tab in this frame.
            ui.ctx().request_repaint();
        }
    }
}
