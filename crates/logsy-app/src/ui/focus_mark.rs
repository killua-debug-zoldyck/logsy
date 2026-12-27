use eframe::egui::style::ScrollAnimation;
use eframe::egui::{Id, Rect, Response, StrokeKind, Ui, pos2};

use super::{Palette, sizes};

/// Draws the line that shows which control has the keyboard, where egui draws
/// none that can be seen: around text fields, and around controls that are
/// switched on.
pub(super) fn mark_focus(ui: &Ui, response: &Response, palette: &Palette) {
    if !response.has_focus() {
        return;
    }
    ui.painter().rect_stroke(
        response.rect,
        sizes::CORNER_RADIUS,
        (sizes::FOCUS_LINE, palette.accent),
        StrokeKind::Inside,
    );
}

/// Gives `response` the name a screen reader says, and shows when it has the
/// keyboard; a scrolled area around it follows it there.
pub(super) fn name_control(ui: &Ui, palette: &Palette, response: &Response, label: String) {
    ui.ctx()
        .accesskit_node_builder(response.id, |node| node.set_label(label));
    follow_focus(ui, response, palette);
}

/// Passes in which a scrolled area follows the keyboard to a control. One is
/// not enough for an area in an area: the inner one scrolls by what of it can
/// be seen, which is nothing until the outer one has brought it into view.
const FOLLOW_PASSES: u64 = 8;

/// `mark_focus` for a control in a scrolled area: the area follows the keyboard
/// to it. Returns where the control is while it follows, for `follow_inside`.
pub(super) fn follow_focus(ui: &Ui, response: &Response, palette: &Palette) -> Option<Rect> {
    mark_focus(ui, response, palette);
    if !response.has_focus() || !has_just_arrived(ui, response.id) {
        return None;
    }
    response.scroll_to_me_animation(None, ScrollAnimation::none());
    ui.ctx().request_repaint();
    Some(response.rect)
}

/// Whether the keyboard came to the control `id`, which has it, in the last few
/// passes. `Response::gained_focus` does not tell: after Shift + Tab egui gives
/// the keyboard to a control that was drawn already, which then seems to have
/// had it.
fn has_just_arrived(ui: &Ui, id: Id) -> bool {
    let now = ui.ctx().cumulative_pass_nr();
    let key = Id::unique("control the keyboard is followed to");
    let since = ui.data_mut(|data| {
        let since = match data.get_temp::<(Id, u64, u64)>(key) {
            Some((one, since, last)) if one == id && last + 1 >= now => since,
            _ => now,
        };
        data.insert_temp(key, (id, since, now));
        since
    });
    now - since < FOLLOW_PASSES
}

/// Lets the area around a scrolled area follow too: to where the control at
/// `at` is once the inner one, which shows `area`, has scrolled to it. That is
/// not all of `area`, which can be higher than a small window has room for.
pub(super) fn follow_inside(ui: &Ui, area: Rect, at: Rect) {
    let top = at.min.y.min(area.max.y - at.height()).max(area.min.y);
    let place = Rect::from_min_size(pos2(at.min.x, top), at.size());
    ui.scroll_to_rect_animation(place, None, ScrollAnimation::none());
}
