use std::ops::Range;
use std::sync::Arc;

use eframe::egui::text::{LayoutJob, TextFormat};
use eframe::egui::{Color32, FontId, Galley, Painter, Stroke};

use super::{Palette, sizes};
use crate::{DisplayKind, DisplayText};

/// Lays out `text` on one line, or on as many rows of `wrap_width` as it
/// needs if that is finite. It is cut at the places `cuts` of the drawn
/// text; `format` is asked for each piece, by its kind and its start.
pub(super) fn lay_out(
    painter: &Painter,
    text: &DisplayText,
    cuts: impl IntoIterator<Item = usize>,
    wrap_width: f32,
    format: impl Fn(DisplayKind, usize) -> TextFormat,
) -> Arc<Galley> {
    let mut cuts: Vec<usize> = cuts.into_iter().collect();
    cuts.sort_unstable();
    let mut job = LayoutJob::default();
    // The view decides where lines break: nowhere, or at the edge of the
    // view. Log text breaks at any character, not only at spaces, so that
    // every row but the last is full and columns stay where they are.
    job.wrap.max_width = wrap_width;
    job.wrap.break_anywhere = true;
    job.break_on_newline = false;
    for run in text.runs() {
        let inside = cuts.iter().filter(|cut| run.drawn.contains(cut));
        let mut start = run.drawn.start;
        for end in inside.copied().chain([run.drawn.end]) {
            let piece = text.text().get(start..end).unwrap_or_default();
            if !piece.is_empty() {
                job.append(piece, 0.0, format(run.kind, start));
            }
            start = end;
        }
    }
    painter.layout_job(job)
}

/// How log text is drawn: the characters themselves, or the name of one that
/// cannot be seen on another background. Where that background is the
/// canvas's own colour, as in a contrast theme, a line below the name sets it
/// apart instead.
pub(super) fn log_text_format(palette: &Palette, font: &FontId, kind: DisplayKind) -> TextFormat {
    let (color, background) = match kind {
        DisplayKind::Plain | DisplayKind::Tab => (palette.primary_text, Color32::TRANSPARENT),
        DisplayKind::Sign => (palette.secondary_text, palette.hover),
    };
    let is_unseen_box = kind == DisplayKind::Sign && background == palette.background;
    TextFormat {
        font_id: font.clone(),
        color,
        background,
        underline: if is_unseen_box {
            Stroke::new(sizes::THIN_LINE, color)
        } else {
            Stroke::NONE
        },
        ..TextFormat::default()
    }
}

/// Makes `format` that of text that was searched for. No other colour has
/// enough contrast there (DESIGN.md).
pub(super) fn mark_match(format: &mut TextFormat, palette: &Palette) {
    format.color = palette.text_on_selection.unwrap_or(palette.primary_text);
    format.background = palette.search_match;
}

/// Where the parts `marks` of a row's text are in the drawn text, as far as
/// they are in it.
pub(super) fn drawn_marks(text: &DisplayText, marks: &[Range<usize>]) -> Vec<Range<usize>> {
    let drawn = marks
        .iter()
        .map(|mark| text.drawn_at(mark.start)..text.drawn_at(mark.end));
    drawn.filter(|mark| !mark.is_empty()).collect()
}

/// Whether a piece that starts at `at` is in one of `marks`.
pub(super) fn is_in(marks: &[Range<usize>], at: usize) -> bool {
    marks.iter().any(|mark| mark.contains(&at))
}
