//! The legend of a chart: each kind of mark with its sample and its name,
//! so that none is told by colour alone.

use eframe::egui::{Color32, Painter, Rect, Sense, Ui, vec2};

use super::series_look::{draw_series_sample, series_color};
use crate::ui::{FillInk, FillMark, FillPattern, Palette, sizes};

/// What a legend entry draws before its name.
#[derive(Clone, Copy, Debug)]
pub(in crate::ui) enum LegendSample {
    /// A block filled in `color` with `pattern`, as the chart's own blocks.
    Block {
        color: Color32,
        pattern: FillPattern,
    },
    /// Series `index`'s line with its marker on it.
    Series(usize),
}

/// One entry of a legend.
#[derive(Clone, Debug)]
pub(in crate::ui) struct LegendEntry {
    pub(in crate::ui) sample: LegendSample,
    pub(in crate::ui) name: String,
}

pub(in crate::ui) fn draw_legend(ui: &mut Ui, palette: &Palette, entries: &[LegendEntry]) -> Rect {
    let drawn = ui.horizontal_wrapped(|ui| {
        for entry in entries {
            let size = vec2(sizes::CHART_LEGEND_SAMPLE, sizes::INTERFACE_TEXT);
            let (place, _) = ui.allocate_exact_size(size, Sense::hover());
            draw_sample(ui, palette, place, entry.sample);
            ui.label(&entry.name);
            ui.add_space(2.0 * sizes::SPACE);
        }
    });
    drawn.response.rect
}

fn draw_sample(ui: &Ui, palette: &Palette, place: Rect, sample: LegendSample) {
    let painter = ui.painter_at(place);
    match sample {
        LegendSample::Block { color, pattern } => {
            draw_fill(&painter, place, pattern, color, palette.background);
        }
        LegendSample::Series(index) => {
            draw_series_sample(&painter, place, index, series_color(palette, index));
        }
    }
}

/// Fills `place` with `pattern` in `color`; lines of the background are
/// drawn in `background`. The bars of a chart and its legend both draw
/// with this, so that a sample is what the bars show.
pub(in crate::ui) fn draw_fill(
    painter: &Painter,
    place: Rect,
    pattern: FillPattern,
    color: Color32,
    background: Color32,
) {
    let painter = painter.with_clip_rect(place.intersect(painter.clip_rect()));
    for mark in pattern.marks(place) {
        match mark {
            FillMark::Block(block) => {
                painter.rect_filled(block, 0.0, color);
            }
            FillMark::Line(ends, ink) => {
                let ink = match ink {
                    FillInk::Colour => color,
                    FillInk::Background => background,
                };
                painter.line_segment(ends, (sizes::THIN_LINE, ink));
            }
        }
    }
}
