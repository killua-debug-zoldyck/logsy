use std::path::PathBuf;

use eframe::egui::{Id, Key, TextEdit, Ui};

use super::focus_mark::follow_focus;
use super::{Palette, sizes};
use crate::ui::buttons::add_primary;

/// What a path field is for, in words.
pub(super) struct PathPurpose {
    /// Tells the field apart from the others.
    pub(super) id: &'static str,
    pub(super) hint: &'static str,
    /// Its name for screen readers.
    pub(super) name: &'static str,
    pub(super) button: &'static str,
}

/// The field for the path of a file or folder to open.
pub(super) const OPEN_PATH: PathPurpose = PathPurpose {
    id: "path to open",
    hint: "Path of a file or folder",
    name: "Path of a file or folder to open",
    button: "Open",
};

/// A field for a path, with its button.
pub(super) struct PathField {
    purpose: &'static PathPurpose,
    text: String,
}

impl PathField {
    pub(super) fn new(purpose: &'static PathPurpose) -> Self {
        Self {
            purpose,
            text: String::new(),
        }
    }

    /// Draws the field and its button, which works only if `enabled`.
    /// Returns the path entered, by Enter in the field or the button.
    pub(super) fn draw(
        &mut self,
        ui: &mut Ui,
        palette: &Palette,
        take_focus: bool,
        enabled: bool,
    ) -> Option<PathBuf> {
        let field = TextEdit::singleline(&mut self.text)
            .id(Id::unique(self.purpose.id))
            .hint_text(self.purpose.hint)
            .desired_width(sizes::PATH_FIELD);
        let response = ui.add(field);
        let response = response.accessible_name(self.purpose.name);
        // A field under a chart is in a scrolled area, which follows it.
        follow_focus(ui, &response, palette);
        if take_focus {
            response.request_focus();
        }
        let entered = response.lost_focus() && ui.input(|input| input.key_pressed(Key::Enter));
        let button = add_primary(ui, palette, enabled, self.purpose.button);
        follow_focus(ui, &button, palette);
        if !enabled || !(entered || button.clicked()) {
            return None;
        }
        // Explorer's "Copy as path" puts it in quotes.
        let path = self.text.trim().trim_matches('"').to_owned();
        if path.is_empty() {
            return None;
        }
        self.text.clear();
        Some(PathBuf::from(path))
    }
}
