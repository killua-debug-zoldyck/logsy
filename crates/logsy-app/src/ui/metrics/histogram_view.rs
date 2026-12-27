//! The histogram of one series in the Metrics tab: a bar per value
//! bin in the shared chart view, then the choices, the exact totals and the
//! values of the chosen bins in words.

use eframe::egui::{Id, Painter, Rect, Ui, pos2};
use logsy_analytics::ValueHistogram;

use super::distribution_below::{Below, draw_below};
use super::histogram_text::{bins_text, no_histogram, outside, totals};
use super::metrics_choices::Chosen;
use super::metrics_text::series_name;
use crate::ActiveMetrics;
use crate::ui::chart::{
    Across, ChartContent, ChartGeometry, ValueAxis, draw_chart, series_color, summary,
};
use crate::ui::{Palette, sizes};

/// Lines of text under the histogram: the choices, the totals, what is in
/// no bin and the chosen bins.
const LINES_BELOW: f32 = 4.0;

/// Draws the histogram of the shown series of `active` into the rest of
/// `ui`, and what is under it; without a histogram, why. `hovered` is the
/// bin that was under the pointer in the frame before. Returns what was
/// chosen under it.
pub(super) fn draw_histogram(
    ui: &mut Ui,
    palette: &Palette,
    active: &mut ActiveMetrics,
    hovered: &mut Option<usize>,
) -> Chosen {
    let below =
        (sizes::CHART_BELOW + LINES_BELOW * sizes::CONTROL_HEIGHT).min(ui.available_height() / 3.0);
    let (mut window, mut selection) = active.bins_view();
    let shown = &*active;
    let index = shown.shown_series();
    let Some(series) = shown.series().get(index) else {
        return Chosen::default();
    };
    let mut lines = Vec::new();
    let mut under = None;
    let mut changed = false;
    match series.distribution() {
        Some(Ok(distribution)) => {
            let histogram = distribution.histogram();
            let height = (ui.available_height() - below).max(sizes::CONTROL_HEIGHT);
            let bins = *histogram.bins();
            let edge = |bin: usize| match bins.range(bin) {
                Some((low, _)) => Some(low),
                None => bins.range(bin.checked_sub(1)?).map(|(_, high)| high),
            };
            let top = window
                .range()
                .filter_map(|bin| histogram.counts().get(bin).copied())
                .max()
                .unwrap_or(0);
            let speak = |bins| bins_text(series, histogram, bins);
            let whole = totals(series, histogram);
            let sum_up = |bins| summary(&whole, &[bins_text(series, histogram, bins)]);
            let name = format!("Values of {} per bin", series_name(series));
            let unit = series.unit().map(|unit| unit.symbol());
            let content = ChartContent {
                name: &name,
                values: ValueAxis::Counts(top),
                across: Across::Bins { edge: &edge, unit },
                speak: &speak,
                summary: &sum_up,
            };
            let color = series_color(palette, index);
            let (pointer, moved, _) = draw_chart(
                ui,
                palette,
                Id::unique("metrics histogram"),
                height,
                (&mut window, &mut selection),
                &content,
                |painter, geometry| draw_bars(painter, geometry, histogram, color),
            );
            changed = moved || pointer != *hovered;
            *hovered = pointer;
            lines.push(whole);
            lines.extend(outside(series));
            lines.push(selection.stretch().map_or_else(
                || "Choose a bin with the arrow keys or a click to see its values.".to_owned(),
                |stretch| bins_text(series, histogram, stretch),
            ));
            under = pointer.map(|bin| {
                let words = bins_text(series, histogram, bin..bin + 1);
                format!("Under the pointer: {words}")
            });
        }
        Some(Err(why)) => lines.push(no_histogram(series, why)),
        None => {}
    }
    let below = Below {
        height: below,
        legend: &[],
        lines: &lines,
        under_pointer: under.as_deref(),
    };
    let chosen = draw_below(ui, palette, shown, &below);
    active.set_bins_view(window, selection);
    if changed {
        ui.ctx().request_repaint();
    }
    chosen
}

/// A bar per bin in view, as high as its count, with a gap between bars
/// when there is room for one.
fn draw_bars(
    painter: &Painter,
    geometry: &ChartGeometry,
    histogram: &ValueHistogram,
    color: eframe::egui::Color32,
) {
    let width = geometry.bucket_width();
    let gap = if width >= 4.0 { 1.0 } else { 0.0 };
    for bin in geometry.first..geometry.first + geometry.len {
        let Some(&count) = histogram.counts().get(bin).filter(|count| **count > 0) else {
            continue;
        };
        let left = geometry.x_of(bin);
        let right = (left + width - gap).max(left + 1.0);
        let place = Rect::from_min_max(
            pos2(left, geometry.y_of(count)),
            pos2(right, geometry.y_of(0)),
        );
        painter.rect_filled(place, 0.0, color);
    }
}
