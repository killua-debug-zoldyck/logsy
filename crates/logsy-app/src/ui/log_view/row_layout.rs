use std::ops::Range;
use std::sync::Arc;

use eframe::egui::epaint::text::{CharIndex, PlacedRow};
use eframe::egui::text::{CCursor, TextFormat};
use eframe::egui::{Color32, Galley, Painter, Pos2, Rect, Stroke, Vec2, pos2, vec2};
use logsy_parser::Severity;
use logsy_workspace::HighlightStyle;

use super::highlight_look::mark_highlight;
use super::level_look::{level_color, selected_level_color};
use super::row_painter::RowLook;
use crate::ui::lay_out_text::{drawn_marks, is_in, lay_out, log_text_format, mark_match};
use crate::ui::sizes;
use crate::{DisplayKind, DisplayText, Row, RowEnd, Selection};

/// The columns of one line that are in view, laid out on one row or, when
/// lines wrap, on as many as it needs: leads from a place on screen to a
/// place in the line's text, and back.
///
/// Only the font knows how wide a character is, so both directions ask the
/// laid out text. Columns would be wrong for wide and combining characters.
pub(super) struct RowLayout {
    text: DisplayText,
    /// Where the level word is in the drawn text. Empty if it is not in view.
    level: Option<(Range<usize>, Severity)>,
    pub(super) galley: Arc<Galley>,
}

impl RowLayout {
    /// Lays out `row` with the parts `marks` of its text marked as matches,
    /// and the parts `highlights` in the style of the rule that marks them. A
    /// match is drawn as a match where a rule marks it too.
    pub(super) fn new(
        painter: &Painter,
        look: &RowLook<'_>,
        row: &Row,
        marks: &[Range<usize>],
        highlights: &[(HighlightStyle, Range<usize>)],
    ) -> Self {
        let text = DisplayText::new(row.text(), look.first_column, look.columns);
        let level = row.level().map(|level| {
            let drawn = text.drawn_at(level.range.start)..text.drawn_at(level.range.end);
            (drawn, level.severity)
        });
        let marks = drawn_marks(&text, marks);
        let highlights: Vec<_> = highlights
            .iter()
            .map(|(style, range)| (*style, text.drawn_at(range.start)..text.drawn_at(range.end)))
            .filter(|(_, range)| !range.is_empty())
            .collect();
        let highlighted = highlights.iter().map(|(_, range)| range);
        let cuts = level
            .iter()
            .map(|(word, _)| word)
            .chain(&marks)
            .chain(highlighted);
        let cuts = cuts.flat_map(|range| [range.start, range.end]);
        let galley = lay_out(painter, &text, cuts, look.wrap_width, |kind, at| {
            let mut format = log_text_format(look.palette, &look.font, kind);
            let severity = severity_at(level.as_ref(), at);
            if let Some(severity) = severity {
                let color = level_color(look.palette, severity);
                look.emphasis.apply(&mut format, color, severity);
            }
            let style = highlights.iter().find(|(_, range)| range.contains(&at));
            if let Some((style, _)) = style {
                mark_highlight(&mut format, look.palette, *style, severity.is_some());
            }
            if is_in(&marks, at) {
                mark_match(&mut format, look.palette);
            }
            format
        });
        Self {
            text,
            level,
            galley,
        }
    }

    /// The same text in the colours of selected text.
    pub(super) fn selected(&self, painter: &Painter, look: &RowLook<'_>) -> Arc<Galley> {
        let level = self.level.as_ref();
        let cuts = level.iter().flat_map(|(word, _)| [word.start, word.end]);
        lay_out(painter, &self.text, cuts, look.wrap_width, |kind, at| {
            let mut format = selected_format(look, kind);
            if let Some(severity) = severity_at(level, at) {
                let color = selected_level_color(look.palette, severity);
                look.emphasis.apply(&mut format, color, severity);
            }
            format
        })
    }

    /// The place in the row's text nearest to `at`, from the top left of the
    /// laid out text. Above or below the text it is on its first or last row.
    /// Right of the text it is the end of what is shown of the line.
    pub(super) fn text_offset_at(&self, at: Vec2, row: &Row) -> usize {
        let y = at.y.clamp(0.0, self.galley.size().y);
        let cursor = self.galley.cursor_from_pos(vec2(at.x.max(0.0), y));
        let drawn = self.text.text().char_indices().nth(cursor.index.0);
        let drawn = drawn.map_or(self.text.text().len(), |(at, _)| at);
        self.text.source_at(drawn).unwrap_or(row.text().len())
    }

    /// Where the place `offset` in the row's text is, from the top left of
    /// the laid out text: a rectangle of no width, as high as its row. At the
    /// left or right end if it is not in view.
    pub(super) fn place_of(&self, offset: usize) -> Rect {
        self.galley.pos_from_cursor(self.cursor_at(offset))
    }

    /// The parts of the rows that the text from `range.start` to
    /// `range.end` of the row's text covers, from the top left of the laid
    /// out text: one for each row it is on. None if it is empty or not in
    /// view.
    pub(super) fn spans(&self, range: Range<usize>) -> Vec<Rect> {
        let (from, to) = (self.char_at(range.start), self.char_at(range.end));
        let mut spans = Vec::new();
        let mut first = 0;
        for placed in &self.galley.rows {
            let count = placed.char_count_including_newline().0;
            let (start, end) = (from.max(first), to.min(first + count));
            if start < end {
                let x = |at: usize| placed.pos.x + placed.x_offset(CharIndex(at - first));
                spans.push(Rect::from_x_y_ranges(
                    x(start)..=x(end),
                    placed.min_y()..=placed.max_y(),
                ));
            }
            first += count;
        }
        spans
    }

    /// The middle of the first row and of the last one, from the top of the
    /// laid out text.
    pub(super) fn row_middles(&self) -> (f32, f32) {
        let middle = |placed: &PlacedRow| placed.rect().center().y;
        let half = self.galley.size().y / 2.0;
        let first = self.galley.rows.first().map_or(half, middle);
        let last = self.galley.rows.last().map_or(half, middle);
        (first, last)
    }

    /// How many rows the line is laid out on.
    pub(super) fn row_count(&self) -> usize {
        self.galley.rows.len().max(1)
    }

    fn char_at(&self, offset: usize) -> usize {
        let drawn = self.text.drawn_at(offset);
        let before = self.text.text().get(..drawn).unwrap_or_default();
        before.chars().count()
    }

    fn cursor_at(&self, offset: usize) -> CCursor {
        CCursor::new(self.char_at(offset))
    }
}

/// The part of `row`'s text that `selection` holds, and whether it goes on
/// behind the text: over the rest of the line, or its end.
pub(super) fn selected_text(row: &Row, selection: &Selection) -> Option<(Range<usize>, bool)> {
    let (start, end) = (selection.start(), selection.end());
    if start == end || end <= row.start() {
        return None;
    }
    let len = row.text().len();
    let text_end = row.source_offset(len)?;
    let is_behind = match row.end() {
        RowEnd::NextLine(next) => start >= next,
        RowEnd::EndOfSource(last) => start >= last,
        RowEnd::Unknown => false,
    };
    if is_behind {
        return None;
    }
    let from = if start <= row.start() {
        0
    } else {
        row.text_offset(start).unwrap_or(len)
    };
    let to = row.text_offset(end).unwrap_or(len);
    Some((from..to.max(from), end > text_end))
}

fn severity_at(level: Option<&(Range<usize>, Severity)>, at: usize) -> Option<Severity> {
    let (word, severity) = level?;
    word.contains(&at).then_some(*severity)
}

/// The same text on the selection colour. The names of characters that cannot
/// be seen are underlined, since their own background is gone.
fn selected_format(look: &RowLook<'_>, kind: DisplayKind) -> TextFormat {
    let mut format = log_text_format(look.palette, &look.font, kind);
    format.color = look.palette.text_on_selection.unwrap_or(format.color);
    TextFormat {
        background: Color32::TRANSPARENT,
        underline: match kind {
            DisplayKind::Plain | DisplayKind::Tab => Stroke::NONE,
            DisplayKind::Sign => Stroke::new(sizes::THIN_LINE, format.color),
        },
        ..format
    }
}

/// Where the text of a row starts on screen, for a layout of this height.
pub(super) fn text_origin(look: &RowLook<'_>, place: Rect, height: f32) -> Pos2 {
    pos2(
        look.text_area.min.x + sizes::SPACE,
        place.center().y - height / 2.0,
    )
}
