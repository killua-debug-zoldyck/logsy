use std::collections::BTreeMap;

use eframe::egui::{Color32, CursorIcon, FontId, Id, Rect, Sense, Ui, pos2, vec2};
use logsy_model::ByteOffset;

use super::level_look::Emphasis;
use super::row_marks_in_view::{bookmarked_lines, highlights_in, matches_in};
use super::row_painter::{RowLook, RowState, draw_row, draw_waiting};
use super::row_places::RowPlaces;
use super::scroll_input::{ScrollInput, read_input};
use super::select_keys::SelectKeys;
use super::select_mouse::{MouseSelection, shown_selection};
use super::spoken_log::speak_log;
use super::view_columns::{caret_column, columns_to_reveal, with_columns};
use super::wrap_fit::{self, Room};
use crate::ui::dialog::is_open;
use crate::ui::scroll_bar::{Axis, ScrollBar};
use crate::ui::{Palette, ReaderSettings, sizes};
use crate::{DisplayText, OpenView, Row, RowSlot, Selection, TabId};

/// The view of raw lines: line numbers, text, and scroll bars of our own.
///
/// egui counts in 32-bit floats, which cannot address the bytes of a large
/// file. So it gets only what is drawn now; the place is the 64-bit offset of
/// [`RowView`](crate::RowView).
#[derive(Default)]
pub struct LogView {
    reader: ReaderSettings,
    /// Columns that each tab is scrolled to the right.
    first_columns: BTreeMap<TabId, usize>,
    input: ScrollInput,
    mouse: MouseSelection,
    /// While lines wrap: how many lines fitted into the view in the last
    /// frame, which the window starts from.
    wrap_rows: Option<usize>,
}

/// What the user asks for in the log, for others to do.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LogAsked {
    /// Copy this selection.
    pub copy: Option<Selection>,
    /// Set or remove the bookmark of the line that starts here.
    pub bookmark: Option<ByteOffset>,
}

impl LogView {
    /// The size of log text, in logical pixels.
    pub fn font_size(&self) -> f32 {
        self.reader.font_size()
    }

    /// How log text is drawn.
    pub fn reader(&self) -> &ReaderSettings {
        &self.reader
    }

    /// How log text is drawn, to change it. Ctrl and the wheel change its size
    /// too.
    pub fn reader_mut(&mut self) -> &mut ReaderSettings {
        &mut self.reader
    }

    /// The view's identifier, for the keyboard focus.
    pub fn id() -> Id {
        Id::unique("log view")
    }

    /// The least height of the view: one row and the scroll bar below it.
    pub(in crate::ui) fn least_height(&self, ui: &Ui) -> f32 {
        self.row_height(ui) + sizes::SCROLL_BAR
    }

    /// The height of a row of log text, with the line spacing.
    fn row_height(&self, ui: &Ui) -> f32 {
        let font = FontId::monospace(self.reader.font_size());
        let gap = self.reader.line_gap();
        ui.fonts_mut(|fonts| (fonts.row_height(&font) + gap).ceil())
    }

    /// Draws `view` into the rest of `ui` and handles the mouse and the keys
    /// that scroll it and select in it. Returns what it does not do itself.
    pub fn draw(&mut self, ui: &mut Ui, palette: &Palette, view: &mut OpenView<'_>) -> LogAsked {
        let area = ui.available_rect_before_wrap();
        let bar = sizes::SCROLL_BAR;
        let rows_area = Rect::from_min_max(area.min, area.max - vec2(bar, bar));
        let response = ui.interact(rows_area, Self::id(), Sense::click_and_drag());
        // Not behind a dialog: keys would scroll what the dialog covers.
        let is_free = ui.memory(|memory| memory.focused().is_none()) && !is_open(ui);
        if response.clicked() || is_free {
            response.request_focus();
        }
        let wanted = read_input(ui, &response, &mut self.input);
        if wanted.zoom != 0 {
            let size = self.reader.font_size() + wanted.zoom as f32;
            self.reader.set_font_size(size);
        }

        let font = FontId::monospace(self.reader.font_size());
        let numbers = FontId::monospace(sizes::LINE_NUMBERS);
        let gap = self.reader.line_gap();
        let row_height = self.row_height(ui);
        let column = width_of(ui, &font, "M");
        let digit = width_of(ui, &numbers, "0");
        let fitting = (rows_area.height() / row_height).floor().max(0.0) as usize;
        let wraps = self.reader.wraps();
        if !wraps {
            self.wrap_rows = None;
        }
        let capacity = self.wrap_rows.map_or(fitting, |rows| rows.min(fitting));
        view.rows.resize(capacity);
        wanted.scroll(view);
        let keys = SelectKeys::read(ui, &response).apply(view);

        let digits = view.now.line_count.max(1).ilog10() + 1;
        // A lane for the bookmark with room on both sides, the number, and
        // room before the text.
        let lanes = sizes::BOOKMARK[0] + 4.0 * sizes::SPACE;
        let gutter = digits.max(sizes::MIN_LINE_DIGITS) as f32 * digit + lanes;
        let text_area =
            Rect::from_min_max(pos2(rows_area.min.x + gutter, area.min.y), rows_area.max);
        let columns = (text_area.width() / column.max(1.0)).ceil().max(1.0) as usize;
        // A wrapped line is laid out only as far as the whole view could show.
        let lines = (rows_area.height() / (row_height - gap).max(1.0)).ceil() as usize;
        let laid_out = if wraps {
            columns.saturating_mul(lines.max(1))
        } else {
            columns
        };
        let window = view.rows.window();
        let caret = caret_column(view, &window);
        let widest = window.iter().map(|slot| match slot {
            RowSlot::Read { row, .. } => DisplayText::columns(row.text()),
            RowSlot::Waiting => 0,
        });
        let last_column = widest.max().unwrap_or(0).saturating_sub(columns / 2);
        let first_column = self.first_columns.entry(view.tab).or_insert(0);
        *first_column = first_column
            .saturating_add_signed(wanted.columns)
            .min(last_column.max(*first_column));
        if wraps {
            // Nothing is to the right of a wrapped line.
            *first_column = 0;
        }
        if !wraps
            && keys.moved
            && let Some(caret) = caret
        {
            if caret < *first_column {
                *first_column = caret;
            } else if caret + 1 >= *first_column + columns {
                *first_column = (caret + 2).saturating_sub(columns);
            }
        }
        if let Some(search) = view.search.as_deref_mut() {
            if wanted.moves() || keys.moved {
                search.revealed();
            }
            if let Some((start, end)) = columns_to_reveal(search, &window) {
                if !wraps {
                    *first_column = with_columns(*first_column, columns, start, end);
                }
                search.revealed();
            }
            if search.mark_rows(&window) {
                ui.ctx().request_repaint();
            }
        }
        if let Some(highlights) = view.highlights.as_deref_mut() {
            let generation = view.now.index.generation();
            if highlights.mark_rows(view.tab, generation, &window) {
                ui.ctx().request_repaint();
            }
        }
        drop(window);

        let painter = ui.painter_at(rows_area);
        painter.rect_filled(
            Rect::from_min_max(area.min, pos2(text_area.min.x, rows_area.max.y)),
            0.0,
            palette.sidebar,
        );
        let mut look = RowLook {
            palette,
            emphasis: Emphasis::for_font(ui, &font),
            font,
            numbers,
            text_area,
            first_column: *first_column,
            columns: laid_out,
            wrap_width: if wraps {
                (text_area.width() - 2.0 * sizes::SPACE).max(column)
            } else {
                f32::INFINITY
            },
            column_width: column,
            selection: None,
        };
        let places = if wraps {
            let room = Room {
                height: rows_area.height(),
                line_height: row_height,
                gap,
                most: fitting,
            };
            let mut heights = wrap_fit::heights(&painter, &look, &view.rows.window(), &room);
            self.wrap_rows = Some(capacity);
            let fitted = wrap_fit::fit_window(&painter, &look, view, &heights, capacity, &room);
            if let Some(capacity) = fitted {
                self.wrap_rows = Some(capacity);
                heights = wrap_fit::heights(&painter, &look, &view.rows.window(), &room);
                ui.ctx().request_repaint();
            }
            RowPlaces::new(rows_area, heights)
        } else {
            let rows = view.rows.window().len();
            RowPlaces::new(rows_area, std::iter::repeat_n(row_height, rows))
        };
        let numbers_area =
            Rect::from_min_max(rows_area.min, pos2(text_area.min.x, rows_area.max.y));
        let bookmark = clicked_number(ui, numbers_area, &places, view);
        let sideways = self
            .mouse
            .select(ui, &response, &painter, &look, &places, view);
        if sideways != 0 {
            *first_column = first_column
                .saturating_add_signed(sideways)
                .min(last_column);
        }
        look.first_column = *first_column;
        look.selection = shown_selection(view);
        let caret = look.selection.map(|selection| selection.active());
        let caret = caret.and_then(|active| view.rows.row_with(active));
        let caret_row = caret.map(Row::start);
        let window = view.rows.window();
        let bookmarked = bookmarked_lines(view, &window);
        for (index, slot) in window.iter().enumerate() {
            let Some(span) = places.span(index) else {
                break;
            };
            let place = Rect::from_x_y_ranges(area.x_range(), span);
            match slot {
                RowSlot::Read { row, line } => {
                    let has_caret = caret_row == Some(row.start());
                    let matches = matches_in(view.search.as_deref(), row, look.selection);
                    let state = RowState {
                        line: *line,
                        has_caret,
                        is_bookmarked: bookmarked.contains(&row.start()),
                        matches,
                        highlights: highlights_in(view.highlights.as_deref(), row),
                    };
                    draw_row(&painter, &look, place, row, &state);
                }
                RowSlot::Waiting => draw_waiting(&painter, &look, place),
            }
        }
        if response.has_focus() {
            painter.rect_stroke(
                rows_area,
                0.0,
                (sizes::FOCUS_LINE, palette.accent),
                eframe::egui::StrokeKind::Inside,
            );
        }
        drop(window);
        speak_log(ui, view, &places);

        let vertical = ScrollBar {
            id: Id::unique("log scroll bar"),
            name: "Place in the file",
            axis: Axis::Vertical,
            track: Rect::from_min_max(pos2(rows_area.max.x, area.min.y), area.max - vec2(0.0, bar)),
            fraction: view.rows.fraction(),
            shown: view.rows.shown_fraction(),
        };
        if let Some(fraction) = vertical.draw(ui, palette) {
            view.rows.to_fraction(fraction);
            view.moved(fraction >= 1.0);
        }
        if wraps {
            return LogAsked {
                copy: keys.copy,
                bookmark,
            };
        }
        let span = last_column.max(*first_column);
        let horizontal = ScrollBar {
            id: Id::unique("log columns bar"),
            name: "Columns",
            axis: Axis::Horizontal,
            track: Rect::from_min_max(
                pos2(text_area.min.x, rows_area.max.y),
                area.max - vec2(bar, 0.0),
            ),
            fraction: *first_column as f64 / span.max(1) as f64,
            shown: columns as f64 / (span + columns) as f64,
        };
        if let Some(fraction) = horizontal.draw(ui, palette) {
            *first_column = (fraction * span as f64).round() as usize;
        }
        LogAsked {
            copy: keys.copy,
            bookmark,
        }
    }

    /// Forgets how far closed tabs were scrolled.
    pub fn keep_only(&mut self, is_open: impl Fn(TabId) -> bool) {
        self.first_columns.retain(|tab, _| is_open(*tab));
    }
}

/// How wide `text` is drawn, whatever font it comes from.
pub(super) fn width_of(ui: &Ui, font: &FontId, text: &str) -> f32 {
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_owned(), font.clone(), Color32::PLACEHOLDER);
    galley.size().x
}

/// The line whose number was clicked. The numbers take clicks and drags for
/// themselves, so that neither sets a place for selecting.
fn clicked_number(
    ui: &Ui,
    area: Rect,
    places: &RowPlaces,
    view: &OpenView<'_>,
) -> Option<ByteOffset> {
    // Tab does not stop here: Ctrl + F2 does the same.
    let response = ui
        .interact(area, Id::unique("line numbers"), Sense::CLICK | Sense::DRAG)
        .on_hover_cursor(CursorIcon::PointingHand);
    if !response.clicked() {
        return None;
    }
    let pointer = response.interact_pointer_pos()?;
    match view.rows.window().get(places.index_at(pointer.y))? {
        RowSlot::Read { row, .. } => Some(row.start()),
        RowSlot::Waiting => None,
    }
}
