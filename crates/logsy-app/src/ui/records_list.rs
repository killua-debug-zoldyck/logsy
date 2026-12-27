//! The records behind the chosen part of a chart, in the panel with
//! the lists: what they are of, and one row per record with its source and
//! the start of its first line. Enter or a click goes to its line.

use eframe::egui::text::{LayoutJob, TextFormat};
use eframe::egui::{Button, FontId, Painter, Rect, Sense, Ui, UiBuilder, pos2, vec2};

use super::cut_text::draw_cut;
use super::focus_mark::mark_focus;
use super::records_text::{notes, row};
use super::row_list::{RowList, Rows};
use super::scrolled_lines::ScrolledLines;
use super::{Palette, sizes};
use crate::{DisplayText, RecordsStage, Workbench};

/// Columns of a text that are laid out, and that a screen reader is given.
const COLUMNS: usize = 1_000;

/// The list, and which record is marked.
pub(super) struct RecordsList {
    list: RowList,
    notes: ScrolledLines,
}

impl Default for RecordsList {
    fn default() -> Self {
        Self {
            list: RowList::new("chart records"),
            notes: ScrolledLines::new("notes of the chart records"),
        }
    }
}

impl RecordsList {
    /// Takes the keyboard.
    pub(super) fn take_focus(&mut self) {
        self.list.take_focus();
    }

    /// Draws the list. A record that is picked shows its line. Returns
    /// whether the user leaves the list with Escape.
    pub(super) fn draw(
        &mut self,
        ui: &mut Ui,
        palette: &Palette,
        workbench: &mut Workbench,
    ) -> bool {
        let Some(records) = workbench.chart_records() else {
            ui.weak(
                "The records behind part of a chart are listed here: choose it in the Events \
                 or Metrics chart and ask to list them.",
            );
            return false;
        };
        let lines = notes(records);
        let is_finding = records.stage() == &RecordsStage::Finding;
        let count = records.records().len() as u64;
        let mut stops = false;
        if is_finding {
            let stop = ui.add(Button::new("Stop"));
            mark_focus(ui, &stop, palette);
            stops = stop.clicked();
        }
        self.draw_notes(ui, palette, &lines);
        let most = (ui.available_width() * sizes::MOMENT_NAME_SHARE).min(sizes::LIST_NAME);
        let draw = |painter: &Painter, place: Rect, index: u64| {
            let Some(index) = usize::try_from(index).ok() else {
                return;
            };
            let (source, text) = row(records, index);
            let left = place.min.x + 2.0 * sizes::SPACE;
            let write = |x: f32, text: String, font: FontId, width: f32| {
                let format = TextFormat::simple(font, palette.primary_text);
                let job = LayoutJob::single_section(text, format);
                draw_cut(
                    painter,
                    pos2(x, place.center().y),
                    job,
                    width,
                    palette.primary_text,
                );
            };
            let interface = FontId::proportional(sizes::INTERFACE_TEXT);
            write(left, source, interface, most);
            let x = left + most + 3.0 * sizes::SPACE;
            let log = FontId::monospace(sizes::LOG_TEXT);
            write(x, shown(&text), log, place.max.x - x);
        };
        let speak = |index: u64| {
            let index = usize::try_from(index).unwrap_or(usize::MAX);
            let (source, text) = row(records, index);
            format!("{source}: {}", shown(&text))
        };
        let rows = Rows {
            name: "Chart records",
            count,
            draw: &draw,
            speak: &speak,
        };
        let done = self.list.draw(ui, palette, &rows);
        let shown_rows = usize::try_from(done.shown.start).unwrap_or(usize::MAX)
            ..usize::try_from(done.shown.end).unwrap_or(usize::MAX);
        workbench.read_chart_records(shown_rows);
        if stops {
            workbench.cancel_chart_records();
            ui.ctx().request_repaint();
        }
        if let Some(picked) = done.picked.and_then(|row| usize::try_from(row).ok()) {
            workbench.go_to_chart_record(picked);
            ui.ctx().request_repaint();
        }
        done.left
    }

    /// The notes, in an area of one height whatever they say, so that the
    /// list does not move under the mark, and leaves the list some rows.
    fn draw_notes(&mut self, ui: &mut Ui, palette: &Palette, lines: &[String]) {
        let rows = sizes::MOMENT_LIST_ROWS * sizes::LIST_ROW;
        let room = (ui.available_height() - rows).min(sizes::MOMENT_NOTES);
        let size = vec2(ui.available_width(), room.max(sizes::CONTROL_HEIGHT));
        let (area, _) = ui.allocate_exact_size(size, Sense::hover());
        let mut child = ui.new_child(UiBuilder::new().max_rect(area));
        self.notes.draw(&mut child, palette, area.height(), lines);
    }
}

/// Log text made safe to show: controls and other unseen characters are
/// written as such.
fn shown(text: &str) -> String {
    DisplayText::new(text, 0, COLUMNS).text().to_owned()
}
