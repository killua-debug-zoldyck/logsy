//! Whether a single-line field was left with Enter: what applies a form.

use eframe::egui::{Key, Response, Ui};

/// Whether `response`'s field lost the keyboard to Enter in this frame.
pub(super) fn is_entered(ui: &Ui, response: &Response) -> bool {
    response.lost_focus() && ui.input(|input| input.key_pressed(Key::Enter))
}
