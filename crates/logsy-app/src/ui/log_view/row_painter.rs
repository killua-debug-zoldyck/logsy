use std::ops::Range;

use eframe::egui::{Align2, FontId, Painter, Rect, Shape, Stroke, StrokeKind, pos2, vec2};

use logsy_workspace::HighlightStyle;

use super::highlight_look::draw_cue;
use super::level_look::Emphasis;
use super::row_layout::{RowLayout, selected_text, text_origin};
use crate::ui::{Palette, sizes};
use crate::{Row, Selection};

/// What is shown of one line besides its text.
#[derive(Clone, Default)]
pub(super) struct RowState<'a> {
    /// Its number, if known.
    pub(super) line: Option<u64>,
    /// Whether the active end of the selection is in it.
    pub(super) has_caret: bool,
    pub(super) is_bookmarked: bool,
    pub(super) matches: RowMatches<'a>,
    /// The parts of its text that highlight rules mark, in order.
    pub(super) highlights: Vec<(HighlightStyle, Range<usize>)>,
}

/// What was searched for in one line, as parts of its text.
#[derive(Clone, Default)]
pub(super) struct RowMatches<'a> {
    /// Every match; those that touch are one.
    pub(super) marks: &'a [Range<usize>],
    /// The match that the user is at.
    pub(super) current: Option<Range<usize>>,
    /// Whether that match is what is selected. It is drawn as a match then.
    pub(super) is_selected: bool,
}

/// What the rows of one frame have in common.
pub(super) struct RowLook<'a> {
    pub(super) palette: &'a Palette,
    pub(super) font: FontId,
    pub(super) numbers: FontId,
    /// How warnings and errors are set apart.
    pub(super) emphasis: Emphasis,
    pub(super) text_area: Rect,
    pub(super) first_column: usize,
    /// How many columns are laid out: those in view, or when lines wrap as
    /// many as the view can show.
    pub(super) columns: usize,
    /// Where rows break: at the right of the text area when lines wrap,
    /// otherwise nowhere (infinite).
    pub(super) wrap_width: f32,
    /// The width of one letter.
    pub(super) column_width: f32,
    /// The selected text, if it is of the file that is shown.
    pub(super) selection: Option<Selection>,
}

/// What stands for a line number that is not known yet.
const UNKNOWN_NUMBER: &str = "?";
/// What marks a line of which only the start is shown.
const CUT_OFF: &str = "cut off";

/// Draws one line. Only the columns in view are laid out, however long it is;
/// when lines wrap, only as many as the view can show.
pub(super) fn draw_row(
    painter: &Painter,
    look: &RowLook<'_>,
    place: Rect,
    row: &Row,
    state: &RowState<'_>,
) {
    let RowState {
        line,
        has_caret,
        is_bookmarked,
        matches,
        highlights,
    } = state;
    let has_caret = *has_caret;
    let text_painter = painter.with_clip_rect(painter.clip_rect().intersect(look.text_area));
    if has_caret {
        text_painter.rect_filled(place, 0.0, look.palette.surface);
    }
    let layout = RowLayout::new(painter, look, row, matches.marks, highlights);
    let origin = text_origin(look, place, layout.galley.size().y);
    let (first_middle, last_middle) = layout.row_middles();
    // The number and the bookmark beside the first row of a wrapped line.
    let number_middle = origin.y + first_middle;
    let number = line.map_or_else(|| UNKNOWN_NUMBER.to_owned(), |line| line.to_string());
    painter.text(
        pos2(look.text_area.min.x - 2.0 * sizes::SPACE, number_middle),
        Align2::RIGHT_CENTER,
        number,
        look.numbers.clone(),
        if has_caret {
            look.palette.primary_text
        } else {
            look.palette.muted_text
        },
    );
    if *is_bookmarked {
        draw_bookmark(painter, look, place.min.x, number_middle);
    }
    let on_screen = |span: Rect| in_place(span.translate(origin.to_vec2()), place, &layout);
    let mut selected_spans = Vec::new();
    let mut caret_place = None;
    if let Some(selection) = &look.selection {
        if !matches.is_selected
            && let Some((range, goes_on)) = selected_text(row, selection)
        {
            selected_spans = layout.spans(range.clone());
            if goes_on {
                // Past the end of the text, on its last row.
                let end = layout.place_of(range.end);
                let after = Rect::from_min_max(end.min, end.max + vec2(look.column_width, 0.0));
                match selected_spans.last_mut() {
                    Some(last) if (last.max.y - end.max.y).abs() < 1.0 => *last = last.union(after),
                    _ => selected_spans.push(after),
                }
            }
            selected_spans = selected_spans.into_iter().map(on_screen).collect();
        }
        let caret = row.text_offset(selection.active());
        if has_caret && let Some(at) = caret {
            let at = on_screen(layout.place_of(at));
            caret_place = Some(Rect::from_min_size(
                at.min,
                vec2(sizes::THIN_LINE, at.height()),
            ));
        }
    }
    text_painter.galley(origin, layout.galley.clone(), look.palette.primary_text);
    if !selected_spans.is_empty() {
        let galley = layout.selected(&text_painter, look);
        for selected in &selected_spans {
            let clip = text_painter.clip_rect().intersect(*selected);
            let painter = text_painter.with_clip_rect(clip);
            painter.rect_filled(*selected, 0.0, look.palette.selection);
            painter.galley(origin, galley.clone(), look.palette.primary_text);
        }
    }
    // After the selection, so that a highlight keeps its sign on it.
    for (style, range) in highlights {
        for span in layout.spans(range.clone()) {
            let span = span.translate(origin.to_vec2());
            let bottom = span.max.y - sizes::THIN_LINE;
            draw_cue(
                &text_painter,
                look.palette,
                *style,
                [span.min.x, span.max.x],
                bottom,
            );
        }
    }
    if let Some(current) = &matches.current
        && !current.is_empty()
    {
        // A frame, so that it does not differ from the others by colour alone.
        for span in layout.spans(current.clone()) {
            text_painter.rect_stroke(
                on_screen(span),
                0.0,
                (sizes::FOCUS_LINE, look.palette.accent),
                StrokeKind::Outside,
            );
        }
    }
    if let Some(caret) = caret_place {
        text_painter.rect_filled(caret, 0.0, look.palette.accent);
    }
    if row.is_cut_off() {
        let galley = painter.layout_no_wrap(
            CUT_OFF.to_owned(),
            look.numbers.clone(),
            look.palette.muted_text,
        );
        let right = look.text_area.max.x - sizes::SPACE;
        let min = pos2(
            right - galley.size().x,
            origin.y + last_middle - galley.size().y / 2.0,
        );
        let behind = Rect::from_min_size(min, galley.size()).expand(sizes::SPACE / 2.0);
        painter.rect_filled(behind, sizes::CORNER_RADIUS, look.palette.hover);
        painter.galley(min, galley, look.palette.muted_text);
    }
}

/// `span`, on screen, as high as the line's place where it is on the
/// line's first or last row, so that the gap between lines is covered too.
fn in_place(span: Rect, place: Rect, layout: &RowLayout) -> Rect {
    let (mut top, mut bottom) = (span.min.y, span.max.y);
    let rows = layout.row_count();
    let row_height = (place.height() / rows as f32).max(1.0);
    if top - place.min.y < row_height {
        top = place.min.y;
    }
    if place.max.y - bottom < row_height {
        bottom = place.max.y;
    }
    Rect::from_x_y_ranges(span.x_range(), top..=bottom)
}

/// Draws the sign of a bookmark at the left of the line's number: a ribbon, so
/// that its shape tells it and not its colour.
fn draw_bookmark(painter: &Painter, look: &RowLook<'_>, place_left: f32, middle: f32) {
    let [width, height] = sizes::BOOKMARK;
    // Clear of the line that shows the focus.
    let left = place_left + sizes::SPACE;
    let top = middle - height / 2.0;
    let (middle, right) = (left + width / 2.0, left + width);
    let (notch, bottom) = (top + height - width / 2.0, top + height);
    // Two convex halves; the notch would make a single one hollow.
    for outer in [left, right] {
        let half = vec![
            pos2(outer, top),
            pos2(middle, top),
            pos2(middle, notch),
            pos2(outer, bottom),
        ];
        painter.add(Shape::convex_polygon(
            half,
            look.palette.accent,
            Stroke::NONE,
        ));
    }
}

/// Draws the place of a line that is being read.
pub(super) fn draw_waiting(painter: &Painter, look: &RowLook<'_>, place: Rect) {
    painter.text(
        pos2(look.text_area.min.x + sizes::SPACE, place.center().y),
        Align2::LEFT_CENTER,
        "...",
        look.font.clone(),
        look.palette.muted_text,
    );
}
