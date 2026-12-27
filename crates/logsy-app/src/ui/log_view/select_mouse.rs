use eframe::egui::{Painter, Pos2, Response, Ui};
use logsy_model::ByteOffset;

use super::row_layout::{RowLayout, text_origin};
use super::row_painter::RowLook;
use super::row_places::RowPlaces;
use crate::{OpenView, Row, RowEnd, RowSlot, Selection, word_at};

/// Rows or columns that the view scrolls in a second for each pixel that the
/// pointer is past its edge while text is being selected.
const SCROLL_PER_PIXEL: f32 = 0.5;
/// The least of it, so that it moves at once.
const SLOWEST: f32 = 10.0;
/// The longest time between two frames that counts, in seconds: after a pause
/// the view does not jump.
const LONGEST_FRAME: f32 = 0.1;

/// Parts of a row and of a column that are not scrolled yet.
#[derive(Default)]
pub(super) struct MouseSelection {
    rest: (f32, f32),
}

impl MouseSelection {
    /// Selects with the mouse: a press sets the place, dragging and
    /// Shift + press extend, a double click selects a word and a triple click
    /// a line. Returns how many columns to scroll.
    pub(super) fn select(
        &mut self,
        ui: &Ui,
        response: &Response,
        painter: &Painter,
        look: &RowLook<'_>,
        places: &RowPlaces,
        view: &mut OpenView<'_>,
    ) -> isize {
        let Some(pointer) = response.interact_pointer_pos() else {
            return 0;
        };
        let is_double = response.double_clicked();
        if is_double || response.triple_clicked() {
            select_around(painter, look, places, view, pointer, is_double);
            return 0;
        }
        if !response.is_pointer_button_down_on() {
            return 0;
        }
        let Some(at) = place_at(painter, look, places, view, pointer) else {
            return 0;
        };
        let (is_new, extends) =
            ui.input(|input| (input.pointer.primary_pressed(), input.modifiers.shift));
        if is_new {
            self.rest = (0.0, 0.0);
        }
        if is_new && !extends {
            view.select(at, at);
            return 0;
        }
        if view
            .selection()
            .is_none_or(|selection| selection.active() != at)
        {
            view.extend_selection(at);
        }
        self.scroll_past_the_edge(ui, places, look, view, pointer)
    }

    fn scroll_past_the_edge(
        &mut self,
        ui: &Ui,
        places: &RowPlaces,
        look: &RowLook<'_>,
        view: &mut OpenView<'_>,
        pointer: Pos2,
    ) -> isize {
        let past = |at: f32, min: f32, max: f32| at - at.clamp(min, max.max(min));
        let down = past(pointer.y, places.area.min.y, places.area.max.y);
        // A wrapping view has no columns to scroll to.
        let right = if look.wrap_width.is_finite() {
            0.0
        } else {
            past(pointer.x, look.text_area.min.x, look.text_area.max.x)
        };
        if down == 0.0 && right == 0.0 {
            self.rest = (0.0, 0.0);
            return 0;
        }
        let seconds = ui.input(|input| input.stable_dt).min(LONGEST_FRAME);
        let step = |past: f32| match past {
            0.0 => 0.0,
            past => past.signum() * (SLOWEST + past.abs() * SCROLL_PER_PIXEL) * seconds,
        };
        self.rest.0 += step(down);
        self.rest.1 += step(right);
        let (rows, columns) = (self.rest.0.trunc(), self.rest.1.trunc());
        self.rest.0 -= rows;
        self.rest.1 -= columns;
        if rows != 0.0 {
            view.scroll_while_selecting(rows as i64);
        }
        // The pointer rests, but the text moves.
        ui.ctx().request_repaint();
        columns as isize
    }
}

/// The source byte at `pointer`; above or below the window, in its first or
/// last row. Right of a line it is the end of what is shown of it, also for a
/// line that is cut off. `None` if the row is being read.
fn place_at(
    painter: &Painter,
    look: &RowLook<'_>,
    places: &RowPlaces,
    view: &OpenView<'_>,
    pointer: Pos2,
) -> Option<ByteOffset> {
    let window = view.rows.window();
    let index = places.index_at(pointer.y);
    if index >= window.len() && pointer.y < places.area.max.y {
        // Below the last line.
        return Some(view.rows.source_end());
    }
    let index = index.min(window.len().saturating_sub(1));
    let RowSlot::Read { row, .. } = window.get(index)? else {
        return None;
    };
    row.source_offset(text_offset_at(painter, look, places, index, row, pointer))
}

/// The place in `row`, the row `index` of the window, nearest to `pointer`.
fn text_offset_at(
    painter: &Painter,
    look: &RowLook<'_>,
    places: &RowPlaces,
    index: usize,
    row: &Row,
    pointer: Pos2,
) -> usize {
    let layout = RowLayout::new(painter, look, row, &[], &[]);
    let span = places.span(index).unwrap_or(places.area.y_range());
    let place = eframe::egui::Rect::from_x_y_ranges(places.area.x_range(), span);
    let origin = text_origin(look, place, layout.galley.size().y);
    layout.text_offset_at(pointer - origin, row)
}

fn select_around(
    painter: &Painter,
    look: &RowLook<'_>,
    places: &RowPlaces,
    view: &mut OpenView<'_>,
    pointer: Pos2,
    only_word: bool,
) {
    let window = view.rows.window();
    let index = places.index_at(pointer.y);
    let Some(RowSlot::Read { row, .. }) = window.get(index) else {
        return;
    };
    let range = if only_word {
        let at = text_offset_at(painter, look, places, index, row, pointer);
        let word = word_at(row.text(), at);
        (row.source_offset(word.start), row.source_offset(word.end))
    } else {
        let end = match row.end() {
            RowEnd::NextLine(end) | RowEnd::EndOfSource(end) => Some(end),
            RowEnd::Unknown => row.source_offset(row.text().len()),
        };
        (Some(row.start()), end)
    };
    if let (Some(start), Some(end)) = range {
        view.select(start, end);
    }
}

/// The selection to draw: none of another file generation.
pub(super) fn shown_selection(view: &OpenView<'_>) -> Option<Selection> {
    let selection = view.selection()?;
    (selection.generation() == view.rows.generation()).then_some(selection)
}
