//! Exporting a chart from under it: a folder, whether a picture goes
//! with the numbers, the button, and how far the export is.

use eframe::egui::{Button, Rect, Ui};

use super::chart_export_text::export_status;
use super::chart_picture::PictureTaker;
use crate::ui::Palette;
use crate::ui::check_marks::check_box;
use crate::ui::focus_mark::follow_focus;
use crate::ui::path_field::{PathField, PathPurpose};
use crate::{ChartExportStage, ChartStamp, ExportedChart, Workbench};

const EXPORT_PATH: PathPurpose = PathPurpose {
    id: "folder to export a chart to",
    hint: "New folder for the export",
    name: "New folder to export the chart to",
    button: "Export",
};

/// The export controls of one chart.
pub(in crate::ui) struct ChartExportView {
    path: PathField,
    with_picture: bool,
    picture: PictureTaker,
    /// Why the last picture could not be used.
    notice: Option<String>,
}

impl Default for ChartExportView {
    fn default() -> Self {
        Self {
            path: PathField::new(&EXPORT_PATH),
            with_picture: true,
            picture: PictureTaker::default(),
            notice: None,
        }
    }
}

impl ChartExportView {
    /// Draws the controls for `chart`, whose picture is `part` of the
    /// screen; `drawn` says in words how a state of it is drawn. Exports
    /// what is asked for.
    pub(in crate::ui) fn draw(
        &mut self,
        ui: &mut Ui,
        palette: &Palette,
        workbench: &mut Workbench,
        (chart, part): (ExportedChart, Rect),
        drawn: impl FnOnce(&Workbench, &ChartStamp) -> String,
    ) {
        if let Some(notice) = self.picture.deliver(ui.ctx(), workbench) {
            self.notice = Some(notice);
        }
        let status = workbench.chart_export().filter(|one| one.chart() == chart);
        let exporting = status.is_some_and(|one| one.stage() == &ChartExportStage::Exporting);
        let busy = exporting || self.picture.is_taking();
        let mut asked = None;
        let mut cancel = false;
        ui.horizontal_wrapped(|ui| {
            asked = self.path.draw(ui, palette, false, !busy);
            let picture = check_box(ui, palette, &mut self.with_picture, "With a picture");
            follow_focus(ui, &picture, palette);
            if busy {
                let stop = ui.add(Button::new("Cancel the export"));
                follow_focus(ui, &stop, palette);
                cancel = stop.clicked();
            }
            // In the same row, so that it is in view with the controls.
            if self.picture.is_taking() {
                ui.label("Taking the picture of the chart…");
            } else if let Some(notice) = &self.notice {
                ui.label(notice.as_str());
            } else if let Some(status) = status {
                ui.label(export_status(status));
            }
        });
        if cancel {
            self.picture.cancel();
            workbench.cancel_chart_export();
            ui.ctx().request_repaint();
        }
        let Some(destination) = asked else {
            return;
        };
        self.notice = None;
        let stamp = workbench.chart_stamp(chart);
        match stamp.filter(|_| self.with_picture) {
            Some(stamp) => {
                let words = drawn(workbench, &stamp);
                self.picture
                    .ask(ui.ctx(), (chart, stamp), words, part, destination);
            }
            None => workbench.export_chart(chart, destination, None),
        }
        ui.ctx().request_repaint();
    }
}
