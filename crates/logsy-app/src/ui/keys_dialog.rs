use eframe::egui::{Grid, RichText, Ui};

use super::commands::{COMMANDS, Menu};
use super::dialog::{DialogFrame, show_framed};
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
        let frame = DialogFrame {
            title: NAME,
            purpose: "Every key of the window, by the menu that has its command.",
            width: sizes::FOLDER_DIALOG,
        };
        let modal = show_framed(
            ui,
            palette,
            frame,
            |ui| {
                // In the order of the menu bar, each menu's keys together
                // (UI polish P46).
                for menu in Menu::ALL {
                    let keyed = COMMANDS
                        .iter()
                        .filter(|command| command.menu == menu)
                        .filter_map(|command| Some((command.keys.shortcut()?, command.does)));
                    let keyed: Vec<_> = keyed.collect();
                    if keyed.is_empty() {
                        continue;
                    }
                    // 12 between menus, 8 within one.
                    ui.add_space(sizes::DIALOG_PAD - sizes::DIALOG_GAP);
                    ui.label(RichText::new(menu.title()).color(palette.secondary_text));
                    Grid::new(("keys of the window", menu.title()))
                        .min_col_width(sizes::KEYS_COLUMN)
                        .show(ui, |ui| {
                            for (keys, does) in keyed {
                                ui.label(ui.ctx().format_shortcut(&keys));
                                ui.label(does);
                                ui.end_row();
                            }
                        });
                }
                false
            },
            |ui, closes| {
                let close = ui.button("Close");
                mark_focus(ui, &close, palette);
                *closes = close.clicked();
            },
        );
        if modal.inner || modal.should_close() {
            self.is_open = false;
        }
    }
}
