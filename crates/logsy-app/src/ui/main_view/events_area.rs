//! The Events chart above the log, and what it asks of the window.

use eframe::egui::Ui;

use super::MainView;

impl MainView {
    /// Draws the Events chart at the top of `ui`, leaving `log` below it.
    pub(super) fn draw_events(&mut self, ui: &mut Ui, log: f32) {
        let palette = self.palette;
        let asked = self.events.draw(ui, &palette, &mut self.workbench, log);
        if asked.chooses_sources {
            self.reading.open(&self.workbench);
            ui.ctx().request_repaint();
        }
        if let Some(source) = asked.sets_up {
            self.drawer.open(&mut self.workbench, source);
            ui.ctx().request_repaint();
        }
        if asked.lists_records {
            self.lists.show_records();
            ui.ctx().request_repaint();
        }
        if let Some(notice) = asked.notice {
            self.notices.add(notice);
        }
    }
}
