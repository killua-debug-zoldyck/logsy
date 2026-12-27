//! The row of tabs of the results panel: one for each list, a cross on those
//! that are there only while asked for.

use eframe::egui::{Align, Button, Layout, Role, Ui, UiBuilder};

use super::Palette;
use super::focus_mark::{mark_focus, name_control};

/// A tab of the row.
pub(super) struct ListTab<K> {
    pub(super) kind: K,
    pub(super) name: &'static str,
    /// Whether it has a cross that closes it.
    pub(super) closes: bool,
}

/// What the user does with a tab.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ListTabAction<K> {
    Show(K),
    Close(K),
}

/// Draws `tabs` in a row, `shown` as chosen.
pub(super) fn draw_list_tabs<K: Copy + PartialEq>(
    ui: &mut Ui,
    palette: &Palette,
    tabs: &[ListTab<K>],
    shown: K,
) -> Option<ListTabAction<K>> {
    let row = UiBuilder::new()
        .layout(Layout::left_to_right(Align::Center))
        .accessibility_role(Role::TabList)
        .accessibility_label("Lists");
    // In a row, so that it is centred in its height and not in the panel's.
    ui.horizontal(|ui| {
        ui.scope_builder(row, |ui| {
            let mut action = None;
            for tab in tabs {
                let is_shown = tab.kind == shown;
                let button = ui.add(Button::selectable(is_shown, tab.name));
                ui.ctx().accesskit_node_builder(button.id, |node| {
                    node.set_role(Role::Tab);
                    node.clear_toggled();
                    node.set_selected(is_shown);
                });
                // egui marks no keyboard on a chosen control.
                mark_focus(ui, &button, palette);
                if button.clicked() {
                    action = Some(ListTabAction::Show(tab.kind));
                }
                if tab.closes {
                    let close = ui.small_button("x");
                    name_control(ui, palette, &close, format!("Close {}", tab.name));
                    if close.clicked() {
                        action = Some(ListTabAction::Close(tab.kind));
                    }
                }
            }
            if action.is_some() {
                ui.ctx().request_repaint();
            }
            action
        })
        .inner
    })
    .inner
}
