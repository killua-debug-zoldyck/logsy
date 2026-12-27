//! The switches of the search bar: Match case, Whole word and Regex, drawn
//! as short signs, each with its name for screen readers and as a tooltip.

use eframe::egui::{Button, Response, Ui};
use logsy_search::CaseSensitivity;

use super::Palette;
use super::focus_mark::name_control;
use crate::SearchInput;

/// Draws the switches of `input`. Returns whether one has the keyboard.
pub(super) fn draw_switches(ui: &mut Ui, palette: &Palette, input: &mut SearchInput) -> bool {
    let mut is_exact = input.case == CaseSensitivity::Sensitive;
    let case = switch(ui, palette, ("Aa", "Match case"), &mut is_exact);
    input.case = if is_exact {
        CaseSensitivity::Sensitive
    } else {
        CaseSensitivity::Insensitive
    };
    let whole_word = ui.add_enabled_ui(!input.is_regex, |ui| {
        let names = ("ab|", "Whole word");
        switch(ui, palette, names, &mut input.whole_word)
            .on_disabled_hover_text(r"In a regular expression, use \b")
    });
    let regex = switch(ui, palette, (".*", "Regex"), &mut input.is_regex);
    [case, whole_word.inner, regex]
        .iter()
        .any(Response::has_focus)
}

/// One switch: its sign on screen, its name for screen readers and in its
/// tooltip. Pressed is said by the reader and drawn as egui's selection.
fn switch(
    ui: &mut Ui,
    palette: &Palette,
    (sign, name): (&str, &str),
    is_on: &mut bool,
) -> Response {
    let button = ui.add(Button::selectable(*is_on, sign));
    // It also shows the keyboard on a switch that is on, where egui does not.
    name_control(ui, palette, &button, name.to_owned());
    if button.clicked() {
        *is_on = !*is_on;
    }
    button.on_hover_text(name)
}
