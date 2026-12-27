//! How a chart series looks besides its colour, so that it is never told by
//! colour alone: its marker and its line pattern (DESIGN.md, chart-series
//! tokens), the same in the plot and the legend.

use eframe::egui::{Color32, Painter, Pos2, Rect, Shape, pos2, vec2};

use crate::ui::{Palette, sizes};

/// Series `index`'s colour; the sixth and later wrap around.
pub(in crate::ui) fn series_color(palette: &Palette, index: usize) -> Color32 {
    palette.series[index % palette.series.len()]
}

/// Draws series `index`'s marker at `at`: circle, square, triangle,
/// diamond, cross or plus.
pub(in crate::ui) fn draw_marker(painter: &Painter, at: Pos2, index: usize, color: Color32) {
    let size = sizes::CHART_MARKER;
    let stroke = (sizes::CHART_LINE, color);
    let corners = |points: &[(f32, f32)]| -> Vec<Pos2> {
        points
            .iter()
            .map(|(x, y)| at + vec2(x * size, y * size))
            .collect()
    };
    match index % sizes::SERIES_DASHES.len() {
        0 => {
            painter.circle_filled(at, size, color);
        }
        1 => {
            painter.rect_filled(
                Rect::from_center_size(at, vec2(2.0, 2.0) * size),
                0.0,
                color,
            );
        }
        2 => {
            painter.add(Shape::convex_polygon(
                corners(&[(0.0, -1.2), (1.1, 0.9), (-1.1, 0.9)]),
                color,
                (0.0, color),
            ));
        }
        3 => {
            painter.add(Shape::convex_polygon(
                corners(&[(0.0, -1.3), (1.3, 0.0), (0.0, 1.3), (-1.3, 0.0)]),
                color,
                (0.0, color),
            ));
        }
        4 => {
            painter.line_segment([at + vec2(-size, -size), at + vec2(size, size)], stroke);
            painter.line_segment([at + vec2(-size, size), at + vec2(size, -size)], stroke);
        }
        _ => {
            painter.line_segment([at + vec2(-size, 0.0), at + vec2(size, 0.0)], stroke);
            painter.line_segment([at + vec2(0.0, -size), at + vec2(0.0, size)], stroke);
        }
    }
}

/// Draws `points` joined in series `index`'s line pattern.
pub(in crate::ui) fn draw_series_line(
    painter: &Painter,
    points: &[Pos2],
    index: usize,
    color: Color32,
) {
    let stroke = (sizes::CHART_LINE, color);
    let dashes = sizes::SERIES_DASHES[index % sizes::SERIES_DASHES.len()];
    if dashes.is_empty() {
        painter.line(points.to_vec(), stroke);
        return;
    }
    // Where in the pattern the line is: which length, and how much of it
    // is left. The pattern goes on from one segment into the next.
    let mut dash = 0;
    let mut left = dashes[0];
    for pair in points.windows(2) {
        let (mut from, to) = (pair[0], pair[1]);
        let mut length = from.distance(to);
        while length > 0.0 {
            let part = left.min(length);
            let until = from + (to - from) * (part / length);
            if dash % 2 == 0 {
                painter.line_segment([from, until], stroke);
            }
            from = until;
            length -= part;
            left -= part;
            if left <= 0.0 {
                dash = (dash + 1) % dashes.len();
                left = dashes[dash];
            }
        }
    }
}

/// Series `index`'s sample for a legend: its line with its marker on it.
pub(in crate::ui) fn draw_series_sample(
    painter: &Painter,
    place: Rect,
    index: usize,
    color: Color32,
) {
    let y = place.center().y;
    let line = [pos2(place.min.x, y), pos2(place.max.x, y)];
    draw_series_line(painter, &line, index, color);
    draw_marker(painter, place.center(), index, color);
}
