use eframe::egui::accesskit::{Orientation, Role};
use eframe::egui::{
    Align, CursorIcon, EventFilter, Frame, Id, Key, Layout, Modifiers, Panel, Rect, Sense, Ui,
    UiBuilder, pos2,
};

use super::focus_mark::mark_focus;
use super::{Palette, sizes};

/// The results panel below the search bar. Its height is changed with the mouse,
/// or with the arrows while its upper edge has the keyboard. egui's own panel
/// can be reached with Tab, but not changed by keys, and does not show that
/// it was reached.
pub(super) struct ListPanel {
    height: f32,
}

impl Default for ListPanel {
    fn default() -> Self {
        Self {
            height: sizes::LIST_PANEL,
        }
    }
}

/// How the list panel is drawn: its frame, and the room it leaves for the
/// rest of the window.
#[derive(Clone, Copy, Debug)]
pub(super) struct PanelLayout {
    /// The frame of the panel, as of the bars.
    pub(super) frame: Frame,
    /// The height that the bars above the log asked for in the last frame.
    pub(super) above: f32,
    /// The least height of the log: one row and its scroll bar.
    pub(super) log: f32,
}

/// The room that the panel keeps at the bottom of the window, for its content
/// to be drawn into once what is above it has been drawn.
#[derive(Clone, Copy, Debug)]
pub(super) struct Room {
    /// Where its content goes.
    place: Rect,
    /// The upper edge, which changes its height: `None` for its row alone.
    edge: Option<Edge>,
}

#[derive(Clone, Copy, Debug)]
struct Edge {
    panel: Rect,
    height: f32,
    most: f32,
    wanted: f32,
}

impl Room {
    /// Whether it is the panel's row of tabs alone.
    pub(super) fn is_row(self) -> bool {
        self.edge.is_none()
    }
}

impl ListPanel {
    /// Keeps the room of the panel at the bottom of what is left of `ui`,
    /// before the bars above the log, so that it is in view in any window.
    /// Its content is drawn by [`Self::fill`] after the search bar above it,
    /// so that Tab comes to the search bar first.
    pub(super) fn reserve(&mut self, ui: &mut Ui, layout: PanelLayout) -> Room {
        let available = ui.available_height();
        // While there is room, the log keeps as much as the list must have.
        let most = available - layout.above - sizes::LIST_PANEL_MIN;
        let most = most.max(sizes::LIST_PANEL_MIN);
        let wanted = self.height.clamp(sizes::LIST_PANEL_MIN, most);
        // In a small window the log gives way first, down to one row, and
        // then the bars above it, which scroll; the list stays whole.
        let height = wanted.min((available - layout.log).max(0.0));
        let panel = Panel::bottom("list").frame(layout.frame).exact_size(height);
        let shown = panel.show(ui, |ui| ui.available_rect_before_wrap());
        Room {
            place: shown.inner,
            edge: Some(Edge {
                panel: shown.response.rect,
                height,
                most,
                wanted,
            }),
        }
    }

    /// Keeps room for the panel as low as its first row, as when none of its
    /// lists has anything. Its height is kept for when they have again.
    pub(super) fn reserve_row(ui: &mut Ui, layout: PanelLayout) -> Room {
        let margins = layout.frame.inner_margin.sum().y + layout.frame.outer_margin.sum().y;
        let height = ui.spacing().interact_size.y + margins;
        let panel = Panel::bottom("list").frame(layout.frame).exact_size(height);
        let place = panel.show(ui, |ui| ui.available_rect_before_wrap()).inner;
        Room { place, edge: None }
    }

    /// Draws the panel's content into the room kept for it, then its upper
    /// edge.
    pub(super) fn fill<R>(
        &mut self,
        ui: &mut Ui,
        palette: &Palette,
        room: Room,
        content: impl FnOnce(&mut Ui) -> R,
    ) -> R {
        let builder = UiBuilder::new()
            .max_rect(room.place)
            .layout(Layout::top_down(Align::Min));
        let shown = content(&mut ui.new_child(builder));
        if let Some(edge) = room.edge {
            let higher = self.edge(ui, palette, edge.panel, edge.height, edge.most);
            // What the log's row takes away is not stored, as the bars may
            // want less in the next frame.
            self.height = if higher == 0.0 {
                edge.wanted
            } else {
                edge.height + higher
            };
        }
        shown
    }

    /// The upper edge. Returns by how much the user makes the panel higher.
    fn edge(&self, ui: &Ui, palette: &Palette, panel: Rect, height: f32, most: f32) -> f32 {
        let half = sizes::SPACE;
        let place = Rect::from_min_max(
            pos2(panel.min.x, panel.min.y - half),
            pos2(panel.max.x, panel.min.y + half),
        );
        let id = Id::unique("edge of the list");
        let response = ui
            .interact(place, id, Sense::click_and_drag())
            .on_hover_and_drag_cursor(CursorIcon::ResizeVertical);
        mark_focus(ui, &response, palette);
        ui.ctx().accesskit_node_builder(id, |node| {
            node.set_role(Role::Splitter);
            node.set_label("Height of the list");
            node.set_orientation(Orientation::Horizontal);
            node.set_numeric_value(f64::from(height));
            node.set_min_numeric_value(f64::from(sizes::LIST_PANEL_MIN.min(height)));
            node.set_max_numeric_value(f64::from(most));
        });
        let mut higher = -response.drag_delta().y;
        if response.has_focus() {
            let filter = EventFilter {
                vertical_arrows: true,
                ..EventFilter::default()
            };
            ui.memory_mut(|memory| memory.set_focus_lock_filter(id, filter));
            let pressed =
                |key| ui.input_mut(|input| input.count_and_consume_key(Modifiers::NONE, key));
            let rows = pressed(Key::ArrowUp) as f32 - pressed(Key::ArrowDown) as f32;
            higher += rows * sizes::LIST_ROW;
        }
        if higher != 0.0 {
            ui.ctx().request_repaint();
        }
        higher
    }
}
