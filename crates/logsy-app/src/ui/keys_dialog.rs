use eframe::egui::{FontId, Grid, Label, RichText, TextStyle, Ui, vec2};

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
            width: sizes::KEYS_DIALOG,
        };
        let modal = show_framed(
            ui,
            palette,
            frame,
            |ui| {
                // In the order of the menu bar, each menu's keys together
                // (UI polish P46), in two columns so that most of them are
                // seen at once.
                let menus: Vec<(&str, Vec<_>)> = Menu::ALL
                    .into_iter()
                    .map(|menu| {
                        let keyed = COMMANDS
                            .iter()
                            .filter(|command| command.menu == menu)
                            .filter_map(|command| {
                                Some((
                                    ui.ctx().format_shortcut(&command.keys.shortcut()?),
                                    command.does,
                                ))
                            });
                        (menu.title(), keyed.collect())
                    })
                    .filter(|(_, keyed): &(_, Vec<_>)| !keyed.is_empty())
                    .collect();
                let split = balanced_split(&menus);
                ui.columns(2, |columns| {
                    for (column, part) in columns.iter_mut().zip([&menus[..split], &menus[split..]])
                    {
                        for (title, keyed) in part {
                            draw_menu(column, title, keyed);
                        }
                    }
                });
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

/// Where the menus are split into two columns of about as many lines.
fn balanced_split(menus: &[(&str, Vec<(String, &str)>)]) -> usize {
    // A menu takes its title and its keys.
    let lines: Vec<usize> = menus.iter().map(|(_, keyed)| keyed.len() + 1).collect();
    let total: usize = lines.iter().sum();
    let mut taken = 0;
    for (index, count) in lines.iter().enumerate() {
        if 2 * (taken + count) > total {
            // The menu that crosses the middle goes where it leaves the
            // columns closer.
            let with = taken + count;
            return if with - total / 2 < total / 2 - taken {
                index + 1
            } else {
                index
            };
        }
        taken += count;
    }
    menus.len()
}

/// One menu's keys under its name, a heading: 12 above the name, 4
/// between the keys, whose words wrap in their column.
fn draw_menu(ui: &mut Ui, title: &str, keyed: &[(String, &str)]) {
    ui.add_space(sizes::DIALOG_PAD - sizes::DIALOG_GAP);
    let family = ui.style().text_styles[&TextStyle::Heading].family.clone();
    ui.label(RichText::new(title).font(FontId::new(sizes::SECTION_TITLE, family)));
    let words = (ui.available_width() - sizes::KEYS_COLUMN - sizes::GAP).max(sizes::KEYS_COLUMN);
    let line = ui.text_style_height(&TextStyle::Body);
    Grid::new(("keys of the window", title))
        .min_col_width(sizes::KEYS_COLUMN)
        .min_row_height(line)
        .spacing(vec2(sizes::GAP, sizes::SPACE))
        .show(ui, |ui| {
            for (keys, does) in keyed {
                ui.label(keys);
                ui.scope(|ui| {
                    ui.set_max_width(words);
                    ui.add(Label::new(*does).wrap());
                });
                ui.end_row();
            }
        });
}
