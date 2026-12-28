//! The welcome screen: what the window shows while no tab is open (UI
//! redesign phase 8). Each way in with its keys, the recent files, and what to
//! try next. It looks at no file: the recent paths are only shown, and they
//! are checked only when the list of recent files is opened.

use eframe::egui::{Button, Rect, RichText, ScrollArea, Ui, UiBuilder, pos2, vec2};

use super::{MainView, sizes};
use crate::command::Action;
use crate::ui::commands::command_of;
use crate::ui::focus_mark::follow_focus;

/// The ways in, as buttons.
const WAYS_IN: [Action; 3] = [Action::EnterPath, Action::OpenFolder, Action::OpenWorkspace];

/// What to try once a file is open, with its keys.
const NEXT: [Action; 4] = [
    Action::Find,
    Action::ToggleBookmark,
    Action::Timeline,
    Action::Events,
];

/// The most recent files that the welcome screen makes room for; more scroll
/// in their list.
const RECENT_ROWS: f32 = 8.0;

impl MainView {
    /// Draws the welcome screen into the rest of `ui`. The guide scrolls in
    /// a small window; the recent files below it keep their room.
    pub(super) fn draw_welcome(&mut self, ui: &mut Ui) {
        let area = ui.available_rect_before_wrap();
        let width = area.width().min(sizes::WELCOME_LIST);
        let area = area.shrink2(vec2((area.width() - width) / 2.0, 2.0 * sizes::SPACE));
        let count = self.lists.recent_in_welcome(&self.workbench, &self.recent);
        let recent = if count == 0 {
            0.0
        } else {
            // Its heading, its buttons and its rows.
            let rows = (count as f32).min(RECENT_ROWS) * sizes::LIST_ROW;
            let wanted = 2.0 * sizes::CONTROL_HEIGHT + 4.0 * sizes::SPACE + rows;
            wanted.min(area.height() / 2.0)
        };
        let split = area.max.y - recent;
        let guide = Rect::from_min_max(area.min, pos2(area.max.x, split));
        let mut asked = None;
        ui.scope_builder(UiBuilder::new().max_rect(guide), |ui| {
            ScrollArea::vertical()
                .id_salt("welcome")
                .auto_shrink([false, false])
                .show(ui, |ui| asked = self.draw_guide(ui));
        });
        if let Some(action) = asked {
            self.asked.push(action);
            ui.ctx().request_repaint();
        }
        if recent > 0.0 {
            let place = Rect::from_min_max(pos2(area.min.x, split), area.max);
            let palette = self.palette;
            let picked = ui.scope_builder(UiBuilder::new().max_rect(place), |ui| {
                let lists = &mut self.lists;
                lists.draw_in_empty_window(ui, &palette, &self.workbench, &mut self.recent)
            });
            if let Some(path) = picked.inner {
                self.open(&[path]);
                ui.ctx().request_repaint();
            }
        }
    }

    /// The ways in and what to try next. Returns the command chosen.
    fn draw_guide(&self, ui: &mut Ui) -> Option<Action> {
        let palette = &self.palette;
        let mut asked = None;
        ui.heading("Open a log");
        ui.label(
            RichText::new("Logsy only reads the files you open; it never changes them.")
                .color(palette.secondary_text),
        );
        ui.add_space(2.0 * sizes::SPACE);
        for action in WAYS_IN {
            let Some(command) = command_of(action) else {
                continue;
            };
            ui.horizontal_wrapped(|ui| {
                let button = ui.add(
                    Button::new(command.label)
                        .min_size(vec2(sizes::WELCOME_BUTTON, sizes::CONTROL_HEIGHT)),
                );
                follow_focus(ui, &button, palette);
                if button.clicked() {
                    asked = Some(action);
                }
                if let Some(keys) = command.keys.shortcut() {
                    ui.label(ui.ctx().format_shortcut(&keys));
                }
                ui.label(RichText::new(command.does).color(palette.secondary_text));
            });
        }
        ui.label("Drop files or folders anywhere in this window: each file opens in its own tab.");
        ui.add_space(2.0 * sizes::SPACE);
        ui.label(RichText::new("Next").heading());
        for action in NEXT {
            let Some(command) = command_of(action) else {
                continue;
            };
            let Some(keys) = command.keys.shortcut() else {
                continue;
            };
            ui.horizontal_wrapped(|ui| {
                ui.label(ui.ctx().format_shortcut(&keys));
                ui.label(RichText::new(command.does).color(palette.secondary_text));
            });
        }
        ui.label(
            RichText::new(
                "Charts and the timeline need the time of each line. The sources sidebar \
                 beside a log says how each file is read; choose a file there to set it up.",
            )
            .color(palette.secondary_text),
        );
        ui.add_space(sizes::SPACE);
        let keys = ui.button("Keyboard shortcuts");
        follow_focus(ui, &keys, palette);
        if keys.clicked() {
            asked = Some(Action::KeyboardShortcuts);
        }
        asked
    }
}
