//! A row of choices, one of which is chosen: a label, then a button per
//! option, each showing the keyboard focus and brought into view by it.

use eframe::egui::Ui;

use super::Palette;
use super::focus_mark::follow_focus;

/// `label`, then a button per option, `now` shown as chosen, in the row
/// that `ui` lays out. Returns another choice, if one was made.
pub(super) fn draw_choice<T: Copy + PartialEq>(
    ui: &mut Ui,
    palette: &Palette,
    label: &str,
    options: impl IntoIterator<Item = (T, String)>,
    now: T,
) -> Option<T> {
    let mut chosen = now;
    ui.label(label);
    for (choice, name) in options {
        let option = ui.selectable_value(&mut chosen, choice, name);
        follow_focus(ui, &option, palette);
    }
    (chosen != now).then_some(chosen)
}
