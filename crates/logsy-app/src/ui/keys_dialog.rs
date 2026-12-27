use eframe::egui::{Grid, ScrollArea, Ui};

use super::commands::COMMANDS;
use super::dialog::show_dialog;
use super::focus_mark::mark_focus;
use super::{Palette, sizes};

const NAME: &str = "Keyboard shortcuts";

/// The keys of the window's commands (Help ▸ Keyboard shortcuts), from the
/// same list as the menus.
#[derive(Default)]
pub(super) struct KeysDialog {
    is_open: bool,
}

impl KeysDialog {
    pub(super) fn open(&mut self) {
        self.is_open = true;
    }

    pub(super) fn draw(&mut self, ui: &Ui, palette: &Palette) {
        if !self.is_open {
            return;
        }
        let modal = show_dialog(ui, palette, NAME, sizes::FOLDER_DIALOG, |ui| {
            ui.heading(NAME);
            // No higher than a small window has room for.
            let room = ui.ctx().content_rect().height() - sizes::DIALOG_CHROME;
            ScrollArea::vertical().max_height(room).show(ui, |ui| {
                Grid::new("keys of the window")
                    .striped(true)
                    .show(ui, |ui| {
                        for command in &COMMANDS {
                            let Some(keys) = command.keys.shortcut() else {
                                continue;
                            };
                            ui.label(ui.ctx().format_shortcut(&keys));
                            ui.label(command.does);
                            ui.end_row();
                        }
                    });
            });
            let close = ui.button("Close");
            mark_focus(ui, &close, palette);
            close.clicked()
        });
        if modal.inner || modal.should_close() {
            self.is_open = false;
        }
    }
}
