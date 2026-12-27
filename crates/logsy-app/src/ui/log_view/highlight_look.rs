use eframe::egui::text::TextFormat;
use eframe::egui::{Color32, Painter, Shape, Stroke, pos2};
use logsy_workspace::{HighlightCue, HighlightStyle};

use crate::ui::{Palette, sizes};

/// The tint behind text of `style`, if it has one.
fn tint(palette: &Palette, style: HighlightStyle) -> Option<Color32> {
    let tints = palette.highlight;
    match style {
        HighlightStyle::Critical => Some(tints.critical),
        HighlightStyle::Important => Some(tints.important),
        HighlightStyle::Notice => Some(tints.notice),
        HighlightStyle::Positive => Some(tints.positive),
        HighlightStyle::Muted => None,
    }
}

/// Makes `format` that of text that a rule of `style` marks (DESIGN.md).
/// Only primary text is readable on a tint. Muted text is secondary text in
/// italic, except a level word, which keeps the colour of its severity.
pub(in crate::ui) fn mark_highlight(
    format: &mut TextFormat,
    palette: &Palette,
    style: HighlightStyle,
    is_level: bool,
) {
    if let Some(tint) = tint(palette, style) {
        format.background = tint;
        format.color = palette.primary_text;
    }
    if style.cue() == HighlightCue::Italic {
        format.italics = true;
        if !is_level {
            format.color = palette.secondary_text;
        }
    }
}

/// Draws the underline of `style` from `left` to `right`, its lowest line at
/// `bottom`. Italic is in the text itself.
pub(in crate::ui) fn draw_cue(
    painter: &Painter,
    palette: &Palette,
    style: HighlightStyle,
    [left, right]: [f32; 2],
    bottom: f32,
) {
    let stroke = Stroke::new(sizes::THIN_LINE, palette.primary_text);
    let line = |y: f32| [pos2(left, y), pos2(right, y)];
    let dashed = |[dash, gap]: [f32; 2]| Shape::dashed_line(&line(bottom), stroke, dash, gap);
    match style.cue() {
        HighlightCue::DoubleUnderline => {
            painter.line_segment(line(bottom), stroke);
            painter.line_segment(line(bottom - sizes::HIGHLIGHT_DOUBLE_GAP), stroke);
        }
        HighlightCue::SolidUnderline => {
            painter.line_segment(line(bottom), stroke);
        }
        HighlightCue::DottedUnderline => {
            let [spacing, radius] = sizes::HIGHLIGHT_DOTS;
            let dots = Shape::dotted_line(&line(bottom), stroke.color, spacing, radius);
            painter.extend(dots);
        }
        HighlightCue::DashedUnderline => {
            painter.extend(dashed(sizes::HIGHLIGHT_DASHES));
        }
        HighlightCue::Italic => {}
    }
}
