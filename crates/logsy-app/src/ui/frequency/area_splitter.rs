//! The splitter under the Events chart: dragged, or moved with Up and Down
//! while it has the keyboard, it makes the chart area taller or shorter.

use eframe::egui::accesskit::Role;
use eframe::egui::{
    CursorIcon, Event, EventFilter, Id, Key, Modifiers, Rect, Sense, Ui, pos2, vec2,
};

use crate::ui::focus_mark::mark_focus;
use crate::ui::{Palette, sizes};

/// Draws the splitter under an area of `height`. Returns by how much the
/// user makes the area taller, or shorter if it is negative.
pub(super) fn draw_splitter(ui: &mut Ui, palette: &Palette, height: f32) -> f32 {
    let (rect, _) =
        ui.allocate_exact_size(vec2(ui.available_width(), sizes::SPLITTER), Sense::hover());
    let id = Id::unique("events chart splitter");
    let response = ui
        .interact(rect, id, Sense::click_and_drag())
        .on_hover_cursor(CursorIcon::ResizeVertical);
    if response.clicked() || response.drag_started() {
        response.request_focus();
    }
    let mut by = if response.dragged() {
        response.drag_delta().y
    } else {
        0.0
    };
    if response.has_focus() {
        let filter = EventFilter {
            vertical_arrows: true,
            ..EventFilter::default()
        };
        ui.memory_mut(|memory| memory.set_focus_lock_filter(id, filter));
        ui.input(|input| {
            for event in &input.events {
                if let Event::Key {
                    key,
                    pressed: true,
                    modifiers: Modifiers::NONE,
                    ..
                } = event
                {
                    match key {
                        Key::ArrowDown => by += sizes::CONTROL_HEIGHT,
                        Key::ArrowUp => by -= sizes::CONTROL_HEIGHT,
                        _ => {}
                    }
                }
            }
        });
    }
    let middle = rect.center().y;
    let line = Rect::from_min_max(
        pos2(rect.min.x, middle - sizes::THIN_LINE / 2.0),
        pos2(rect.max.x, middle + sizes::THIN_LINE / 2.0),
    );
    let colour = if response.hovered() || response.dragged() {
        palette.accent
    } else {
        palette.border
    };
    ui.painter().rect_filled(line, 0.0, colour);
    mark_focus(ui, &response, palette);
    ui.ctx().accesskit_node_builder(id, |node| {
        node.set_role(Role::Splitter);
        node.set_label("Height of the Events chart: Up and Down change it");
        node.set_value(format!("{} pixels", height.round()));
    });
    by
}
