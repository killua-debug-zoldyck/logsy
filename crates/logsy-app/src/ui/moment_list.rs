//! The answers of the other logs to one moment of the timeline, in
//! the panel with the lists.

use eframe::egui::text::{LayoutJob, TextFormat};
use eframe::egui::{FontId, Painter, Rect, Sense, Ui, UiBuilder, pos2, vec2};

use super::cut_text::draw_cut;
use super::row_list::{RowList, Rows};
use super::scrolled_lines::ScrolledLines;
use super::{Palette, sizes};
use crate::{DisplayText, Moment, MomentAnswer, Workbench};

/// Columns of a text that are laid out, and that a screen reader is given.
const COLUMNS: usize = 1_000;

/// The list, and which answer is marked.
pub(super) struct MomentList {
    list: RowList,
    notes: ScrolledLines,
}

impl Default for MomentList {
    fn default() -> Self {
        Self {
            list: RowList::new("moment"),
            notes: ScrolledLines::new("notes of the moment"),
        }
    }
}

impl MomentList {
    /// Takes the keyboard.
    pub(super) fn take_focus(&mut self) {
        self.list.take_focus();
    }

    /// Draws the list. A row that is picked shows its log. Returns whether
    /// the user leaves the list with Escape.
    pub(super) fn draw(
        &mut self,
        ui: &mut Ui,
        palette: &Palette,
        workbench: &mut Workbench,
    ) -> bool {
        let timeline = workbench.timeline();
        let Some(moment) = timeline.and_then(|timeline| timeline.moment()) else {
            return false;
        };
        let answers = &moment.answers;
        self.draw_notes(ui, palette, moment);
        // The name takes a share, so that the answer is seen in a narrow
        // window too.
        let most = (ui.available_width() * sizes::MOMENT_NAME_SHARE).min(sizes::LIST_NAME);
        let draw = |painter: &Painter, place: Rect, index: u64| {
            let Some(answer) = at(answers, index) else {
                return;
            };
            let left = place.min.x + 2.0 * sizes::SPACE;
            let text = |x: f32, text: String, width: f32| {
                let font = FontId::proportional(sizes::INTERFACE_TEXT);
                let format = TextFormat::simple(font, palette.primary_text);
                let job = LayoutJob::single_section(text, format);
                let at = pos2(x, place.center().y);
                draw_cut(painter, at, job, width, palette.primary_text);
            };
            text(left, safe(&answer.label), most);
            let x = left + most + 3.0 * sizes::SPACE;
            text(x, safe(&answer.outcome.to_string()), place.max.x - x);
        };
        let speak = |index: u64| at(answers, index).map_or_else(String::new, said);
        let rows = Rows {
            name: "Same moment",
            count: answers.len() as u64,
            draw: &draw,
            speak: &speak,
        };
        let done = self.list.draw(ui, palette, &rows);
        let picked = done.picked.and_then(|row| at(answers, row));
        if let Some(source) = picked.map(|answer| answer.source) {
            workbench.show_source(source);
            ui.ctx().request_repaint();
        }
        done.left
    }

    /// What holds for all answers and the marked one in full, which its row
    /// may cut. The area has one height whatever it says, so that the list
    /// does not move under the mark, and leaves the list some rows.
    fn draw_notes(&mut self, ui: &mut Ui, palette: &Palette, moment: &Moment) {
        let rows = sizes::MOMENT_LIST_ROWS * sizes::LIST_ROW;
        let room = (ui.available_height() - rows).min(sizes::MOMENT_NOTES);
        let size = vec2(ui.available_width(), room.max(sizes::CONTROL_HEIGHT));
        let (area, _) = ui.allocate_exact_size(size, Sense::hover());
        let mut child = ui.new_child(UiBuilder::new().max_rect(area));
        let marked = self.list.marked().and_then(|row| at(&moment.answers, row));
        let lines = notes(moment, marked);
        self.notes.draw(&mut child, palette, area.height(), &lines);
    }
}

fn notes(moment: &Moment, marked: Option<&MomentAnswer>) -> Vec<String> {
    let Some(time) = moment.at else {
        return vec!["The marked event has no time, so no view was moved.".to_owned()];
    };
    let mut lines = vec![format!("At {time} in the other logs.")];
    if moment.answers.is_empty() {
        lines.push("There is no other log.".to_owned());
    }
    if moment.is_filtered {
        lines.push("Filters are on: only the events that the timeline shows count.".to_owned());
    }
    lines.extend(marked.map(said));
    lines
}

fn at(answers: &[MomentAnswer], index: u64) -> Option<&MomentAnswer> {
    answers.get(usize::try_from(index).ok()?)
}

/// An answer in one text.
fn said(answer: &MomentAnswer) -> String {
    safe(&format!("{}: {}", answer.label, answer.outcome))
}

/// A name can hold characters that cannot be seen, and so can a reason.
fn safe(text: &str) -> String {
    DisplayText::new(text, 0, COLUMNS).text().to_owned()
}
