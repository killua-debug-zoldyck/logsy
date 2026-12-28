//! The few signs Logsy draws where a word does not fit (UI polish P2, owner
//! decision D4): drawn as egui shapes, so no font is bundled (ADR 0001) and
//! each is as sharp at every scale and in a contrast theme. Every sign is a
//! button with a name for screen readers and a tooltip.

use eframe::egui::{Button, Response, Sense, Stroke, Ui, vec2};

use super::focus_mark::name_control;
use super::{Palette, sizes};

/// A small frameless button with a cross, which closes or clears what
/// `name` says. Its cross is drawn in the colour egui gives the button's
/// text in its state, Secondary text when idle.
pub(super) fn cross_button(ui: &mut Ui, palette: &Palette, name: &str) -> Response {
    let side = sizes::CONTROL_HEIGHT - sizes::SPACE;
    let button = Button::new("").frame(false).min_size(vec2(side, side));
    let response = ui.add(button).interact(Sense::click());
    let color = if response.hovered() || response.has_focus() {
        palette.primary_text
    } else {
        palette.secondary_text
    };
    let center = response.rect.center();
    let arm = 0.22 * side;
    let stroke = Stroke::new(1.5 * sizes::THIN_LINE, color);
    let painter = ui.painter();
    painter.line_segment([center + vec2(-arm, -arm), center + vec2(arm, arm)], stroke);
    painter.line_segment([center + vec2(-arm, arm), center + vec2(arm, -arm)], stroke);
    name_control(ui, palette, &response, name.to_owned());
    response.on_hover_text(name)
}
