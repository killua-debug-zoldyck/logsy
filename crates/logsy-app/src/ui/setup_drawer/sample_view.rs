//! The live sample of the drawer: the file's first records as the chosen
//! profile reads them, the time, the level and each field underlined,
//! joined lines said, and the counts under them. It draws the preview that the drawer
//! asked for; it reads nothing itself.

use eframe::egui::accesskit::Live;
use eframe::egui::text::{LayoutJob, TextFormat};
use eframe::egui::{FontId, Painter, Rect, Sense, Stroke, Ui, UiBuilder, pos2, vec2};

use super::sample_text::{SampleRow, sample_counts, sample_row};
use crate::ui::cut_text::draw_cut;
use crate::ui::focus_mark::follow_focus;
use crate::ui::row_list::{RowList, Rows};
use crate::ui::{Palette, sizes};
use crate::{PreviewReport, PreviewStage, Workbench};

/// The sample's list.
pub(super) struct SampleView {
    list: RowList,
}

impl Default for SampleView {
    fn default() -> Self {
        Self {
            list: RowList::new("live sample"),
        }
    }
}

impl SampleView {
    /// Draws the preview of `workbench`, or why there is none. `is_utf8`
    /// tells whether the places of the time and the level can be shown.
    pub(super) fn draw(
        &mut self,
        ui: &mut Ui,
        palette: &Palette,
        workbench: &Workbench,
        is_utf8: bool,
    ) {
        let stage = workbench.preview_state().map(|preview| &preview.stage);
        match stage {
            None => said(ui, "No profile is chosen: the file is read as text only."),
            Some(PreviewStage::Reading) => said(ui, "Reading the start of the file…"),
            Some(PreviewStage::Failed(why)) => said(ui, &format!("No sample: {}", safe(why))),
            Some(PreviewStage::Ready(report)) => {
                if workbench.is_preview_stale() {
                    said(ui, "The file was replaced since; choose the profile again.");
                }
                self.draw_list(ui, palette, report, is_utf8);
                said(ui, &sample_counts(&report.preview.totals));
            }
        }
    }

    fn draw_list(&mut self, ui: &mut Ui, palette: &Palette, report: &PreviewReport, is_utf8: bool) {
        let count = report.preview.records.len() as u64;
        let height = sizes::SAMPLE_ROWS * sizes::LIST_ROW;
        let size = vec2(ui.available_width(), height);
        let (area, _) = ui.allocate_exact_size(size, Sense::hover());
        let mut child = ui.new_child(UiBuilder::new().max_rect(area));
        let mono = FontId::monospace(sizes::LOG_TEXT);
        let draw = |painter: &Painter, place: Rect, index: u64| {
            let row = sample_row(report, index as usize, is_utf8);
            let job = layout(&row, &mono, palette);
            let width = place.width() - 3.0 * sizes::SPACE;
            let at = pos2(place.min.x + 2.0 * sizes::SPACE, place.center().y);
            draw_cut(painter, at, job, width, palette.primary_text);
        };
        let speak = |index: u64| spoken(&sample_row(report, index as usize, is_utf8));
        let rows = Rows {
            name: "Your file, as this profile reads it",
            count,
            draw: &draw,
            speak: &speak,
        };
        self.list.draw(&mut child, palette, &rows);
        // A scrolled drawer follows the keyboard to the list.
        if let Some(response) = self.list.response(ui) {
            follow_focus(ui, &response, palette);
        }
    }
}

/// The row as laid out: its line number, its text with the time and the
/// level underlined, and how many lines were joined to it.
fn layout(row: &SampleRow, font: &FontId, palette: &Palette) -> LayoutJob {
    let plain = TextFormat::simple(font.clone(), palette.primary_text);
    let mut marked = plain.clone();
    marked.underline = Stroke::new(sizes::FOCUS_LINE, palette.accent);
    let mut job = LayoutJob::default();
    let number = TextFormat::simple(font.clone(), palette.secondary_text);
    job.append(&format!("{} ", row.line), 0.0, number.clone());
    let marks = [row.time.clone(), row.level.clone()];
    let fields = row.fields.iter().map(|(_, range)| range.clone());
    let mut at = 0;
    let mut starts: Vec<_> = marks.into_iter().flatten().chain(fields).collect();
    starts.sort_by_key(|range| range.start);
    for range in starts {
        let (Some(before), Some(inside)) =
            (row.text.get(at..range.start), row.text.get(range.clone()))
        else {
            continue;
        };
        job.append(before, 0.0, plain.clone());
        job.append(inside, 0.0, marked.clone());
        at = range.end;
    }
    job.append(row.text.get(at..).unwrap_or_default(), 0.0, plain);
    if row.joined > 0 {
        job.append(&format!("  +{} joined", row.joined), 0.0, number);
    }
    job
}

/// What a screen reader says of a row.
fn spoken(row: &SampleRow) -> String {
    let part = |range: &Option<std::ops::Range<usize>>| {
        range.clone().and_then(|range| row.text.get(range))
    };
    let mut said = format!("line {}: {}", row.line, row.text);
    if let Some(time) = part(&row.time) {
        said.push_str(&format!(". Time: {time}"));
    }
    if let Some(level) = part(&row.level) {
        said.push_str(&format!(". Level: {level}"));
    }
    for (name, range) in &row.fields {
        if let Some(value) = row.text.get(range.clone()) {
            said.push_str(&format!(". {name}: {value}"));
        }
    }
    match row.joined {
        0 => {}
        1 => said.push_str(". 1 line joined to it"),
        joined => said.push_str(&format!(". {joined} lines joined to it")),
    }
    said
}

/// A line that screen readers say when it changes.
fn said(ui: &mut Ui, text: &str) {
    let label = ui.label(text);
    ui.ctx()
        .accesskit_node_builder(label.id, |node| node.set_live(Live::Polite));
}

fn safe(text: &str) -> String {
    crate::DisplayText::new(&text.replace('\n', " "), 0, 400)
        .text()
        .to_owned()
}
