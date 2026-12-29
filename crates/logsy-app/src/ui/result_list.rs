use eframe::egui::{Align2, Button, FontId, Grid, Painter, Pos2, Rect, Ui, pos2, vec2};
use logsy_model::SourceId;

use super::focus_mark::mark_focus;
use super::lay_out_text::{drawn_marks, is_in, lay_out, log_text_format, mark_match};
use super::number_text::grouped;
use super::row_list::{RowList, Rows};
use super::{Palette, sizes};
use crate::{ActiveSearch, DisplayText, ResultText, Workbench};

/// What the empty list says: each key, plainly, and what it does.
const KEYS: [(&str, &str); 3] = [
    ("Enter", "Search the file that is shown"),
    ("F3", "Next match"),
    ("Shift + F3", "Previous match"),
];

/// Columns of a result that are laid out, and that a screen reader is given.
const COLUMNS: usize = 1_000;

/// The list of the matches of a search.
pub(super) struct ResultList {
    list: RowList,
    /// The current match when the list was drawn last.
    current: Option<u64>,
}

impl Default for ResultList {
    fn default() -> Self {
        Self {
            list: RowList::new("matches"),
            current: None,
        }
    }
}

impl ResultList {
    /// Takes the keyboard.
    pub(super) fn take_focus(&mut self) {
        self.list.take_focus();
    }

    /// Draws the list and goes to what the user picks. Returns whether the
    /// user leaves it with Escape.
    pub(super) fn draw(
        &mut self,
        ui: &mut Ui,
        palette: &Palette,
        workbench: &mut Workbench,
    ) -> bool {
        let shown = workbench.view().map(|view| view.source.id());
        let Some(search) = workbench.active_search() else {
            draw_keys(ui);
            return false;
        };
        if shown != Some(search.source()) {
            let input = search.input().clone();
            if draw_whose(ui, palette, workbench, search.source(), shown.is_some()) {
                workbench.search(input);
                ui.ctx().request_repaint();
                return false;
            }
        }
        let Some(search) = workbench.active_search() else {
            return false;
        };
        let kept = search.totals().kept;
        let current = search.current_index();
        if self.current != current {
            self.current = current;
            if let Some(current) = current {
                self.list.mark(current);
            }
        }
        let look = ResultLook::new(ui, palette, search, kept);
        let draw = |painter: &Painter, place: Rect, index: u64| {
            look.draw_row(painter, place, search, index);
        };
        let speak = |index: u64| spoken(search, index);
        let rows = Rows {
            name: "Matches",
            count: kept,
            draw: &draw,
            speak: &speak,
        };
        let done = self.list.draw(ui, palette, &rows);
        workbench.read_results(done.shown);
        if let Some(picked) = done.picked {
            workbench.go_to_result(picked);
            // Parts that are drawn already show the old place.
            ui.ctx().request_repaint();
        }
        done.left
    }
}

/// Says whose matches the list has, when that is not the file that is shown.
/// Returns whether the user asks to search the file that is shown.
fn draw_whose(
    ui: &mut Ui,
    palette: &Palette,
    workbench: &Workbench,
    searched: SourceId,
    can_search: bool,
) -> bool {
    let label = workbench.session().source(searched);
    let label = label.map_or("", |source| source.label());
    let label = DisplayText::new(label, 0, COLUMNS);
    ui.horizontal_wrapped(|ui| {
        ui.label(format!("These matches are in {}.", label.text()));
        let button = ui.add_enabled(can_search, Button::new("Search this file"));
        mark_focus(ui, &button, palette);
        button.clicked()
    })
    .inner
}

/// What the rows of the list have in common.
struct ResultLook<'a> {
    palette: &'a Palette,
    font: FontId,
    numbers: FontId,
    /// Room for the line numbers, and the space around them.
    gutter: f32,
}

impl<'a> ResultLook<'a> {
    fn new(ui: &Ui, palette: &'a Palette, search: &ActiveSearch, kept: u64) -> Self {
        let numbers = FontId::monospace(sizes::LINE_NUMBERS);
        let last = search.result(kept.saturating_sub(1));
        let digits = last.map_or(1, |last| last.line_number.max(1).ilog10() + 1);
        let sample = "0".repeat(digits.max(sizes::MIN_LINE_DIGITS) as usize);
        let sample = ui
            .painter()
            .layout_no_wrap(sample, numbers.clone(), palette.muted_text);
        Self {
            palette,
            font: FontId::monospace(sizes::LOG_TEXT),
            numbers,
            gutter: sample.size().x + 4.0 * sizes::SPACE,
        }
    }

    fn draw_row(&self, painter: &Painter, place: Rect, search: &ActiveSearch, index: u64) {
        let Some(found) = search.result(index) else {
            return;
        };
        let at = pos2(place.min.x + self.gutter, place.center().y);
        painter.text(
            pos2(at.x - 2.0 * sizes::SPACE, at.y),
            Align2::RIGHT_CENTER,
            found.line_number,
            self.numbers.clone(),
            self.palette.muted_text,
        );
        match search.text(index) {
            Some(Ok(text)) => self.draw_text(painter, at, text),
            Some(Err(reason)) => {
                self.draw_note(painter, at, &format!("cannot be read: {reason}"));
            }
            None if search.is_stale() => {
                self.draw_note(painter, at, "from the old file");
            }
            None => {
                self.draw_note(painter, at, "...");
            }
        }
    }

    fn draw_text(&self, painter: &Painter, at: Pos2, result: &ResultText) {
        let text = DisplayText::new(&result.text, 0, COLUMNS);
        let marks = drawn_marks(&text, std::slice::from_ref(&result.matched));
        let cuts = marks.iter().flat_map(|mark| [mark.start, mark.end]);
        let galley = lay_out(painter, &text, cuts, f32::INFINITY, |kind, at| {
            let mut format = log_text_format(self.palette, &self.font, kind);
            if is_in(&marks, at) {
                mark_match(&mut format, self.palette);
            }
            format
        });
        let left = if result.cut_before {
            self.draw_note(painter, at, "(...) ").max.x
        } else {
            at.x
        };
        let top = at.y - galley.size().y / 2.0;
        painter.galley(pos2(left, top), galley, self.palette.primary_text);
    }

    fn draw_note(&self, painter: &Painter, at: Pos2, note: &str) -> Rect {
        painter.text(
            at,
            Align2::LEFT_CENTER,
            note,
            self.font.clone(),
            self.palette.muted_text,
        )
    }
}

/// The number first, so that it can be told from digits in the text.
fn spoken(search: &ActiveSearch, index: u64) -> String {
    let number = search.result(index).map_or(0, |found| found.line_number);
    let number = format!("Line {}", grouped(number));
    match search.text(index) {
        Some(Ok(result)) => {
            let text = DisplayText::new(&result.text, 0, COLUMNS);
            format!("{number}: {}", text.text())
        }
        Some(Err(_)) | None => number,
    }
}

/// Says, while there is no search, how to search and step: each key in
/// Primary text, then what it does in Secondary, in two columns.
fn draw_keys(ui: &mut Ui) {
    Grid::new("keys of the matches")
        .spacing(vec2(sizes::GROUP_GAP, sizes::SPACE))
        .show(ui, |ui| {
            for (keys, does) in KEYS {
                ui.label(keys);
                ui.weak(does);
                ui.end_row();
            }
        });
}
