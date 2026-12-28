//! The menu bar of the window: every command of [`COMMANDS`], in its menu,
//! with its keys, whether or not a file is open.

use eframe::egui::Ui;

use super::MainView;
use super::workspace::is_busy;
use crate::command::{Action, CommandState, unavailable};
use crate::ui::commands::{COMMANDS, Menu};
use crate::ui::menu_bar::{MenuItem, show_menu_bar};

/// The commands that begin a group of their menu, with a line above them
/// (UI polish P47): open, workspace, tabs, exit; tabs, panels, how logs
/// look; how sources are read, analyses; moving between bookmarks, their
/// list and export.
const GROUP_STARTS: [Action; 7] = [
    Action::OpenWorkspace,
    Action::CloseTab,
    Action::Exit,
    Action::SourcesSidebar,
    Action::Highlights,
    Action::Timeline,
    Action::Bookmarks,
];

impl MainView {
    /// Draws the menu bar. A command chosen in it is acted on in the next
    /// frame, with the keys pressed then, as if its keys were pressed.
    pub(super) fn draw_menus(&mut self, ui: &mut Ui) {
        let palette = self.palette;
        let titles = Menu::ALL.map(Menu::title);
        let mut chosen = None;
        show_menu_bar(ui, &palette, &titles, |index, ui| {
            // Only for a menu that is open.
            let state = self.command_state();
            let menu = Menu::ALL[index];
            for (place, command) in COMMANDS
                .iter()
                .filter(|command| command.menu == menu)
                .enumerate()
            {
                if place > 0 && GROUP_STARTS.contains(&command.action) {
                    ui.separator();
                }
                let keys = command.keys.shortcut();
                let keys = keys.map(|keys| ui.ctx().format_shortcut(&keys));
                let item = MenuItem {
                    label: command.label,
                    shortcut: keys.as_deref(),
                    unavailable: unavailable(command.action, &state),
                    checked: (command.action == Action::SourcesSidebar)
                        .then(|| !self.sidebar.is_closed()),
                };
                if item.show(ui, &palette) {
                    chosen = Some(command.action);
                }
            }
        });
        if let Some(action) = chosen {
            self.asked.push(action);
            ui.ctx().request_repaint();
        }
    }

    /// What decides which commands can run now.
    fn command_state(&mut self) -> CommandState {
        let timeline_shown = self.is_timeline_shown();
        let workspace_busy = is_busy(&self.workbench);
        let has_bookmarks = self.workbench.has_listed_bookmarks();
        let session = self.workbench.session();
        let tabs = session.tabs().len();
        let has_sources = !session.sources().is_empty();
        let can_reopen = session.can_reopen();
        let view = self.workbench.view();
        let log_shown = view.is_some();
        let selection = view.and_then(|view| view.selection());
        CommandState {
            tabs,
            log_shown,
            timeline_shown,
            events_shown: self.workbench.is_frequency_shown(),
            has_sources,
            text_selected: selection.is_some_and(|one| !one.is_empty()),
            can_reopen,
            has_bookmarks,
            workspace_busy,
        }
    }
}
