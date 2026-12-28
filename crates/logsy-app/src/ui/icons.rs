//! The few signs Logsy draws where a word does not fit (UI polish P2, owner
//! decision D4): drawn as egui shapes, so no font is bundled (ADR 0001) and
//! each is as sharp at every scale and in a contrast theme. Every sign that
//! is a button has a name for screen readers and a tooltip.

use eframe::egui::{
    Button, Color32, Painter, Pos2, Response, Sense, Shape, Stroke, Ui, pos2, vec2,
};

use super::focus_mark::name_control;
use super::{Palette, sizes};

/// Which way a chevron points.
#[derive(Clone, Copy)]
pub(super) enum Way {
    Up,
    Down,
}

/// A small frameless button with a cross, which closes or clears what
/// `name` says. Its cross is drawn in the colour egui gives the button's
/// text in its state, Secondary text when idle.
pub(super) fn cross_button(ui: &mut Ui, palette: &Palette, name: &str) -> Response {
    let response = sign_button(ui, true);
    let color = sign_color(&response, palette);
    let center = response.rect.center();
    let arm = 0.22 * response.rect.height();
    let stroke = Stroke::new(1.5 * sizes::THIN_LINE, color);
    let painter = ui.painter();
    painter.line_segment([center + vec2(-arm, -arm), center + vec2(arm, arm)], stroke);
    painter.line_segment([center + vec2(-arm, arm), center + vec2(arm, -arm)], stroke);
    name_control(ui, palette, &response, name.to_owned());
    response.on_hover_text(name)
}

/// A small frameless button with a chevron that points `way`, which goes to
/// what `name` says; `tip` adds its key. Muted while it cannot be used.
pub(super) fn chevron_button(
    ui: &mut Ui,
    palette: &Palette,
    (name, tip): (&str, &str),
    way: Way,
    is_enabled: bool,
) -> Response {
    let response = sign_button(ui, is_enabled);
    let color = if is_enabled {
        sign_color(&response, palette)
    } else {
        palette.muted_text
    };
    let center = response.rect.center();
    let arm = 0.2 * response.rect.height();
    let rise = match way {
        Way::Up => -arm / 2.0,
        Way::Down => arm / 2.0,
    };
    let stroke = Stroke::new(1.5 * sizes::THIN_LINE, color);
    let points = vec![
        center + vec2(-arm, -rise),
        center + vec2(0.0, rise),
        center + vec2(arm, -rise),
    ];
    ui.painter().add(Shape::line(points, stroke));
    name_control(ui, palette, &response, name.to_owned());
    response.on_hover_text(tip).on_disabled_hover_text(tip)
}

/// Paints the sign of a bookmark, a ribbon, with its top left at `top_left`
/// and `height` high: its shape tells it, not its colour.
pub(super) fn paint_ribbon(painter: &Painter, top_left: Pos2, height: f32, color: Color32) {
    let width = sizes::BOOKMARK[0];
    let (left, top) = (top_left.x, top_left.y);
    let (middle, right) = (left + width / 2.0, left + width);
    let (notch, bottom) = (top + height - width / 2.0, top + height);
    // Two convex halves; the notch would make a single one hollow.
    for outer in [left, right] {
        let half = vec![
            pos2(outer, top),
            pos2(middle, top),
            pos2(middle, notch),
            pos2(outer, bottom),
        ];
        painter.add(Shape::convex_polygon(half, color, Stroke::NONE));
    }
}

/// A square button as high as a control less the room around it, with no
/// text: the sign is painted on it.
fn sign_button(ui: &mut Ui, is_enabled: bool) -> Response {
    let side = sizes::CONTROL_HEIGHT - sizes::SPACE;
    let button = Button::new("").frame(false).min_size(vec2(side, side));
    ui.add_enabled(is_enabled, button).interact(Sense::click())
}

/// Secondary text when idle, Primary under the pointer or with the keyboard.
fn sign_color(response: &Response, palette: &Palette) -> Color32 {
    if response.hovered() || response.has_focus() {
        palette.primary_text
    } else {
        palette.secondary_text
    }
}
