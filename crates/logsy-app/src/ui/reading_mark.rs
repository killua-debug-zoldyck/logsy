//! The shape beside the label that says how a source is read, so that the
//! labels differ by shape and text, not by colour alone.

use eframe::egui::{Painter, Rect, Shape, Stroke, Ui, pos2, vec2};

use super::{Palette, sizes};
use crate::ReadingLabel;

/// Draws the shape of `label` in a square of the height of a line, at the
/// cursor of `ui`.
pub(super) fn draw_reading_mark(ui: &mut Ui, palette: &Palette, label: &ReadingLabel) {
    let side = sizes::INTERFACE_TEXT;
    let (place, _) = ui.allocate_exact_size(vec2(side, side), eframe::egui::Sense::hover());
    paint(ui.painter(), place, palette, label);
}

fn paint(painter: &Painter, place: Rect, palette: &Palette, label: &ReadingLabel) {
    let center = place.center();
    let radius = place.width() * 0.35;
    let line = |color| Stroke::new(sizes::FOCUS_LINE, color);
    match label {
        // Read: a full disc.
        ReadingLabel::Profile(_) => {
            painter.circle_filled(center, radius, palette.accent);
        }
        // Ready to set up: a ring.
        ReadingLabel::SetUp => {
            painter.circle_stroke(center, radius, line(palette.accent));
        }
        // Something is missing: a triangle that stands on its base.
        ReadingLabel::NeedsTimeZone | ReadingLabel::NeedsYear => {
            let points = vec![
                pos2(center.x, center.y - radius),
                pos2(center.x + radius, center.y + radius),
                pos2(center.x - radius, center.y + radius),
            ];
            painter.add(Shape::convex_polygon(points, palette.warning, Stroke::NONE));
        }
        // Text only: a bar.
        ReadingLabel::TextOnly => {
            let ends = [
                pos2(center.x - radius, center.y),
                pos2(center.x + radius, center.y),
            ];
            painter.line_segment(ends, line(palette.secondary_text));
        }
        // Not yet known: a small dot.
        ReadingLabel::Looking => {
            painter.circle_filled(center, radius * 0.4, palette.secondary_text);
        }
        // Cannot be read: a cross.
        ReadingLabel::CannotRead(_) => {
            let stroke = line(palette.error);
            let (a, b) = (vec2(radius, radius), vec2(radius, -radius));
            painter.line_segment([center - a, center + a], stroke);
            painter.line_segment([center - b, center + b], stroke);
        }
    }
}
