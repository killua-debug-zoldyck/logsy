//! Lines of text in an area of a given height, which the keyboard scrolls.

use eframe::egui::{Label, ScrollArea, Sense, Ui};

use crate::ui::focus_mark::follow_focus;
use crate::ui::{Palette, sizes};

/// What is on screen of the lines, besides their text.
pub(super) struct ScrolledLines {
    id: &'static str,
    /// Whether they did not all fit when they were drawn last. Only then they
    /// take the keyboard, which scrolls to them.
    overflows: bool,
}

impl ScrolledLines {
    pub(super) fn new(id: &'static str) -> Self {
        Self {
            id,
            overflows: false,
        }
    }

    pub(super) fn draw(&mut self, ui: &mut Ui, palette: &Palette, height: f32, lines: &[String]) {
        let sense = if self.overflows {
            Sense::focusable_noninteractive()
        } else {
            Sense::hover()
        };
        let area = ScrollArea::vertical()
            .id_salt(self.id)
            .max_height(height.max(sizes::CONTROL_HEIGHT))
            .min_scrolled_height(sizes::CONTROL_HEIGHT)
            .auto_shrink([false, true])
            .show(ui, |ui| {
                for line in lines {
                    let label = ui.add(Label::new(line).sense(sense));
                    follow_focus(ui, &label, palette);
                }
            });
        let overflows = area.content_size.y > area.inner_rect.height() + 0.5;
        if overflows != self.overflows {
            self.overflows = overflows;
            ui.ctx().request_repaint();
        }
    }
}
