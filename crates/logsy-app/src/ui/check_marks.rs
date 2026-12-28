//! Checkboxes and radio buttons with a box that can be seen. egui draws the
//! box in the fill of an idle control, which is close to the panels behind
//! it, and with no edge: an unchecked box was only its label (UI polish
//! P34). Here the box has an edge in Muted text, at least 3:1 against every
//! surface, as WCAG asks of the shape of a control; in a contrast theme it
//! has the theme's own edge.

use eframe::egui::{Checkbox, RadioButton, Response, Stroke, Ui, WidgetText};

use super::{Palette, sizes};

/// A checkbox for `checked`.
pub(super) fn check_box(
    ui: &mut Ui,
    palette: &Palette,
    checked: &mut bool,
    text: impl Into<WidgetText>,
) -> Response {
    edged(ui, palette, |ui| ui.add(Checkbox::new(checked, text)))
}

/// A radio button that is on when `selected`.
pub(super) fn radio(
    ui: &mut Ui,
    palette: &Palette,
    selected: bool,
    text: impl Into<WidgetText>,
) -> Response {
    edged(ui, palette, |ui| ui.add(RadioButton::new(selected, text)))
}

/// A radio button that sets `current` to `value` when clicked.
pub(super) fn radio_value<V: PartialEq>(
    ui: &mut Ui,
    palette: &Palette,
    current: &mut V,
    value: V,
    text: impl Into<WidgetText>,
) -> Response {
    let mut response = radio(ui, palette, *current == value, text);
    if response.clicked() && *current != value {
        *current = value;
        response.mark_changed();
    }
    response
}

/// Draws `add` with an edge on the idle box. Only the idle look changes:
/// hovered, pressed and focused keep theirs. The style is changed on `ui`
/// itself and put back, not in a child `Ui`, which would wrap on its own in
/// a wrapping row.
fn edged(ui: &mut Ui, palette: &Palette, add: impl FnOnce(&mut Ui) -> Response) -> Response {
    let edge = palette.control_edge.unwrap_or(palette.muted_text);
    let idle = ui.visuals().widgets.inactive.bg_stroke;
    ui.visuals_mut().widgets.inactive.bg_stroke = Stroke::new(sizes::THIN_LINE, edge);
    let response = add(ui);
    ui.visuals_mut().widgets.inactive.bg_stroke = idle;
    response
}
