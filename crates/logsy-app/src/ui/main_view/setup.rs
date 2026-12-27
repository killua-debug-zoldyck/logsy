//! Where the sources sidebar and the setup drawer go: the sidebar on the
//! left of the log, the drawer on its right in a wide window and in its
//! place in a narrow one.

use eframe::egui::{Frame, Margin, Panel, Ui};
use logsy_model::SourceId;

use super::MainView;
use crate::ui::setup_drawer::DrawerDone;
use crate::ui::sizes;

impl MainView {
    /// Draws the sidebar, and the drawer beside the log if `is_wide`.
    /// Returns the source whose drawer is open.
    pub(super) fn draw_sidebar_and_drawer(
        &mut self,
        ui: &mut Ui,
        is_wide: bool,
    ) -> Option<SourceId> {
        let palette = self.palette;
        let chosen = self.drawer.source();
        if let Some(source) = self.sidebar.draw(ui, &palette, &mut self.workbench, chosen) {
            self.drawer.open(&mut self.workbench, source);
            ui.ctx().request_repaint();
        }
        if chosen.is_some() && is_wide {
            let done = Panel::right("setup drawer")
                .frame(self.drawer_frame())
                .resizable(true)
                .default_size(sizes::DRAWER)
                .min_size(sizes::SIDEBAR)
                .show(ui, |ui| self.drawer.draw(ui, &palette, &mut self.workbench));
            self.drawer_done(done.inner);
        }
        chosen
    }

    /// Draws the drawer over all of `ui`, in the place of the log.
    pub(super) fn draw_drawer_in_place(&mut self, ui: &mut Ui) {
        let palette = self.palette;
        let done = self
            .drawer_frame()
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.set_height(ui.available_height());
                self.drawer.draw(ui, &palette, &mut self.workbench)
            })
            .inner;
        self.drawer_done(done);
    }

    fn drawer_frame(&self) -> Frame {
        Frame::new()
            .fill(self.palette.surface)
            .inner_margin(Margin::same((2.0 * sizes::SPACE) as i8))
    }

    /// Reads again what the drawer's choice changed.
    fn drawer_done(&mut self, done: Option<DrawerDone>) {
        if let Some(DrawerDone::Applied(changed)) = done {
            self.read_again(changed);
        }
    }
}
