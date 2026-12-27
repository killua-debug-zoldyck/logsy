use eframe::egui::Ui;

use super::commands::shortcuts;
use super::dialog;
use crate::command::Action;

/// The shortcuts pressed in this frame. Nothing else sees their keys. None
/// acts behind a dialog, which keeps its keys.
///
/// They need Ctrl or are function keys, and none is one that a text field
/// uses, so none takes a key away from typing.
pub(super) fn pressed(ui: &Ui, editing_note: bool) -> Vec<Action> {
    if dialog::is_open(ui) {
        return Vec::new();
    }
    ui.input_mut(|input| {
        shortcuts()
            .filter(|(_, action, _)| {
                !editing_note || matches!(action, Action::SaveWorkspace | Action::SaveAs)
            })
            .filter(|(shortcut, ..)| input.consume_shortcut(shortcut))
            .map(|(_, action, _)| action)
            .collect()
    })
}
