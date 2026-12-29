//! The switches of the search bar: Match case, Whole word and Regex, drawn
//! as short signs, each with its name for screen readers and as a tooltip.

use eframe::egui::{Button, Response, Ui};
use logsy_search::CaseSensitivity;

use super::Palette;
use super::focus_mark::name_control;
use crate::SearchInput;

/// Draws the switches of `input`. Returns whether one has the keyboard.
pub(super) fn draw_switches(ui: &mut Ui, palette: &Palette, input: &mut SearchInput) -> bool {
    draw_named_switches(ui, palette, input, "").0
}

/// [`draw_switches`] for one of several inputs: each switch's name for
/// screen readers ends with `whose`, such as ", rule 2". Returns also how
/// wide the switches are, with the room between them.
pub(super) fn draw_named_switches(
    ui: &mut Ui,
    palette: &Palette,
    input: &mut SearchInput,
    whose: &str,
) -> (bool, f32) {
    let mut is_exact = input.case == CaseSensitivity::Sensitive;
    let case = switch(ui, palette, ("Aa", "Match case", whose), &mut is_exact);
    input.case = if is_exact {
        CaseSensitivity::Sensitive
    } else {
        CaseSensitivity::Insensitive
    };
    let whole_word = ui.add_enabled_ui(!input.is_regex, |ui| {
        let names = ("ab|", "Whole word", whose);
        switch(ui, palette, names, &mut input.whole_word)
            .on_disabled_hover_text(r"In a regular expression, use \b")
    });
    let regex = switch(ui, palette, (".*", "Regex", whose), &mut input.is_regex);
    let switches = [case, whole_word.inner, regex];
    let has_focus = switches.iter().any(Response::has_focus);
    let width = switches
        .iter()
        .map(|switch| switch.rect.width())
        .sum::<f32>()
        + 2.0 * ui.spacing().item_spacing.x;
    (has_focus, width)
}

/// One switch: its sign on screen, its name in its tooltip and, followed by
/// `whose`, for screen readers. Pressed is said by the reader and drawn as
/// egui's selection.
fn switch(
    ui: &mut Ui,
    palette: &Palette,
    (sign, name, whose): (&str, &str, &str),
    is_on: &mut bool,
) -> Response {
    let button = ui.add(Button::selectable(*is_on, sign));
    // It also shows the keyboard on a switch that is on, where egui does not.
    name_control(ui, palette, &button, format!("{name}{whose}"));
    if button.clicked() {
        *is_on = !*is_on;
    }
    button.on_hover_text(name)
}
