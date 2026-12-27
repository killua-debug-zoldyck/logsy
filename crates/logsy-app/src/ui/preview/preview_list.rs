//! The previewed records, one row each: line, time, level, fields and the
//! start of its first line, with what is wrong written in place.

use eframe::egui::text::{LayoutJob, TextFormat};
use eframe::egui::{FontId, Painter, Rect, Ui, pos2};
use logsy_parser::Previewed;

use super::preview_text;
use crate::PreviewReport;
use crate::ui::cut_text::draw_cut;
use crate::ui::log_view::level_look::{Emphasis, level_color};
use crate::ui::row_list::{RowList, Rows};
use crate::ui::{Palette, sizes};

pub(super) struct PreviewList {
    list: RowList,
    /// The height that the list had when it was drawn last; `None` before.
    height: Option<f32>,
}

impl Default for PreviewList {
    fn default() -> Self {
        Self {
            list: RowList::new("preview"),
            height: None,
        }
    }
}

impl PreviewList {
    /// Draws the list into `ui` and returns the marked record.
    pub(super) fn draw(
        &mut self,
        ui: &mut Ui,
        palette: &Palette,
        report: &PreviewReport,
    ) -> Option<usize> {
        let count = report.preview.records.len();
        // The first record is marked at first. After a change of size the
        // marked one comes into view again.
        let height = ui.available_height();
        if self.height.replace(height) != Some(height) && count > 0 {
            self.list.mark(self.list.marked().unwrap_or(0));
        }
        let mono = FontId::monospace(sizes::LOG_TEXT);
        let emphasis = Emphasis::for_font(ui, &mono);
        let draw = |painter: &Painter, place: Rect, index: u64| {
            let Some(record) = report.preview.records.get(index as usize) else {
                return;
            };
            let mut format = TextFormat::simple(mono.clone(), palette.primary_text);
            let mut job = LayoutJob::default();
            let row = preview_text::row(report, index as usize);
            for (part, text) in row.into_iter().enumerate() {
                let mut format = format.clone();
                if part == preview_text::LEVEL_PART
                    && let Previewed::Value { value, .. } = record.severity
                {
                    let color = level_color(palette, value);
                    format.color = color;
                    emphasis.apply(&mut format, color, value);
                }
                let gap = if part == 0 { 0.0 } else { 3.0 * sizes::SPACE };
                job.append(&text, gap, format);
            }
            format.color = palette.primary_text;
            let width = place.width() - 3.0 * sizes::SPACE;
            let at = pos2(place.min.x + 2.0 * sizes::SPACE, place.center().y);
            draw_cut(painter, at, job, width, format.color);
        };
        let speak = |index: u64| preview_text::row(report, index as usize).join(", ");
        let rows = Rows {
            name: "Previewed records",
            count: count as u64,
            draw: &draw,
            speak: &speak,
        };
        self.list.draw(ui, palette, &rows);
        self.list.marked().map(|row| row as usize)
    }
}
