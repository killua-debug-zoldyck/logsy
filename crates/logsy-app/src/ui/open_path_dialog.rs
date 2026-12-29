use std::path::PathBuf;

use eframe::egui::Ui;

use super::buttons::add_primary;
use super::dialog::{DialogFrame, show_framed};
use super::focus_mark::mark_focus;
use super::form::{form, row as form_row};
use super::path_field::{OPEN_PATH, PathField};
use super::{Palette, sizes};

const NAME: &str = "Open a file or folder";
/// The label of the field.
const PATH: &str = "Path";

/// Asks for the path of a file or folder to open (File ▸ Open file…).
pub(super) struct OpenPathDialog {
    is_open: bool,
    takes_focus: bool,
    field: PathField,
}

impl Default for OpenPathDialog {
    fn default() -> Self {
        Self {
            is_open: false,
            takes_focus: false,
            field: PathField::new(&OPEN_PATH),
        }
    }
}

impl OpenPathDialog {
    /// Opens it with the keyboard in the field, which keeps what was typed
    /// before.
    pub(super) fn open(&mut self) {
        self.is_open = true;
        self.takes_focus = true;
    }

    /// Draws the dialog, if it is open. Returns the path entered, by Enter in
    /// the field or by Open, and closes then.
    pub(super) fn draw(&mut self, ui: &Ui, palette: &Palette) -> Option<PathBuf> {
        if !self.is_open {
            return None;
        }
        let take_focus = std::mem::take(&mut self.takes_focus);
        let frame = DialogFrame {
            title: NAME,
            purpose: "Each file opens in a tab of its own; nothing is changed.",
            width: sizes::FOLDER_DIALOG,
        };
        let button = self.field.button();
        let field = &mut self.field;
        let modal = show_framed(
            ui,
            palette,
            frame,
            |ui| {
                ui.set_min_width(ui.available_width());
                // One labelled row, as in every dialog; to the body's right
                // edge.
                let entered = form(ui, "open path form", &[PATH], |ui, shape| {
                    form_row(ui, PATH, |ui| {
                        field.draw_field(ui, palette, take_focus, shape.control)
                    })
                });
                (entered, false)
            },
            |ui, asked| {
                let open = add_primary(ui, palette, true, button);
                mark_focus(ui, &open, palette);
                asked.0 |= open.clicked();
                let cancel = ui.button("Cancel");
                mark_focus(ui, &cancel, palette);
                asked.1 = cancel.clicked();
            },
        );
        let closes = modal.should_close();
        let (asks, cancel) = modal.inner;
        let path = if asks { self.field.take_path() } else { None };
        if path.is_some() || cancel || closes {
            self.is_open = false;
            ui.ctx().request_repaint();
        }
        path
    }
}
