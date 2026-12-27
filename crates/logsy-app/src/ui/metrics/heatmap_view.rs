//! The heatmap of one series in the Metrics tab: a cell per time
//! bucket and value bin in the shared chart view, shaded by its count, then
//! the choices, the shades with their counts, the exact totals and the
//! counts of the chosen buckets in words.

use eframe::egui::{Color32, Id, Painter, Rect, Ui, pos2};
use logsy_analytics::ValueHeatmap;

use super::distribution_below::{Below, draw_below};
use super::heatmap_shades::{shade_color, shade_legend, shade_of, shade_ranges};
use super::heatmap_text::{buckets_text, no_heatmap, totals};
use super::histogram_text::outside;
use super::metrics_choices::Chosen;
use super::metrics_text::series_name;
use crate::ActiveMetrics;
use crate::ui::chart::{
    Across, ChartContent, ChartGeometry, ValueAxis, draw_chart, series_color, summary,
};
use crate::ui::{Palette, sizes};

/// Lines of text under the heatmap: the choices, the shades, the totals,
/// what is in no bin and the chosen buckets.
const LINES_BELOW: f32 = 5.0;

/// Draws the heatmap of the shown series of `active` into the rest of `ui`,
/// over the same time buckets, in view and chosen, as its lines; without a
/// heatmap, why. `hovered` is the bucket that was under the pointer in the
/// frame before. Returns what was chosen under it.
pub(super) fn draw_heatmap(
    ui: &mut Ui,
    palette: &Palette,
    active: &mut ActiveMetrics,
    hovered: &mut Option<usize>,
) -> Chosen {
    let below =
        (sizes::CHART_BELOW + LINES_BELOW * sizes::CONTROL_HEIGHT).min(ui.available_height() / 3.0);
    let mut window = *active.window();
    let mut selection = *active.selection();
    let shown = &*active;
    let index = shown.shown_series();
    let Some(series) = shown.series().get(index) else {
        return Chosen::default();
    };
    let mut lines = Vec::new();
    let mut legend = Vec::new();
    let mut under = None;
    let mut changed = false;
    match series
        .distribution()
        .map(|one| one.as_ref().map(|one| one.heatmap()))
    {
        Some(Ok(Ok(heatmap))) => {
            let height = (ui.available_height() - below).max(sizes::CONTROL_HEIGHT);
            let bins = heatmap.value_bins();
            let span = bins
                .range(0)
                .zip(bins.range(bins.len().saturating_sub(1)))
                .map(|((low, _), (_, high))| (low, high));
            let top = window
                .range()
                .flat_map(|row| (0..bins.len()).filter_map(move |bin| heatmap.count(row, bin)))
                .max()
                .unwrap_or(0);
            let ranges = shade_ranges(top);
            let color = series_color(palette, index);
            legend = shade_legend(&ranges, palette.background, color);
            let time_of = |buckets| {
                let range = heatmap.time_buckets().time_range(buckets)?;
                Some((range.start(), range.end()))
            };
            let speak = |buckets| buckets_text(series, heatmap, buckets);
            let whole = totals(series, heatmap);
            let names: Vec<_> = legend.iter().map(|entry| entry.name.as_str()).collect();
            let described = format!("{whole} Shades: {}.", names.join(", "));
            let sum_up = |buckets| summary(&described, &[buckets_text(series, heatmap, buckets)]);
            let name = format!("Values of {} per time bucket and bin", series_name(series));
            let unit = series.unit().map(|unit| unit.symbol());
            let content = ChartContent {
                name: &name,
                values: ValueAxis::Numbers { span, unit },
                across: Across::Time(&time_of),
                speak: &speak,
                summary: &sum_up,
            };
            let shades = Shades {
                ranges: &ranges,
                background: palette.background,
                color,
            };
            let (pointer, moved, _) = draw_chart(
                ui,
                palette,
                Id::unique("metrics heatmap"),
                height,
                (&mut window, &mut selection),
                &content,
                |painter, geometry| draw_cells(painter, geometry, heatmap, &shades),
            );
            changed = moved || pointer != *hovered;
            *hovered = pointer;
            lines.push(whole);
            lines.extend(outside(series));
            lines.push(selection.stretch().map_or_else(
                || "Choose a bucket with the arrow keys or a click to see its values.".to_owned(),
                |stretch| buckets_text(series, heatmap, stretch),
            ));
            under = pointer.map(|bucket| {
                let words = buckets_text(series, heatmap, bucket..bucket + 1);
                format!("Under the pointer: {words}")
            });
        }
        Some(Ok(Err(why)) | Err(why)) => lines.push(no_heatmap(series, why)),
        None => {}
    }
    let below = Below {
        height: below,
        legend: &legend,
        lines: &lines,
        under_pointer: under.as_deref(),
    };
    let chosen = draw_below(ui, palette, shown, &below);
    *active.window_mut() = window;
    *active.selection_mut() = selection;
    if changed {
        ui.ctx().request_repaint();
    }
    chosen
}

/// How cells are shaded.
struct Shades<'s> {
    ranges: &'s [(u64, u64)],
    background: Color32,
    color: Color32,
}

/// A cell per time bucket in view and value bin with values, shaded by its
/// count; cells without one are not drawn.
fn draw_cells(
    painter: &Painter,
    geometry: &ChartGeometry,
    heatmap: &ValueHeatmap,
    shades: &Shades<'_>,
) {
    let bins = heatmap.value_bins();
    let width = geometry.bucket_width().max(1.0);
    for row in geometry.first..geometry.first + geometry.len {
        let left = geometry.x_of(row);
        for bin in 0..bins.len() {
            let Some(count) = heatmap.count(row, bin).filter(|count| *count > 0) else {
                continue;
            };
            let (Some(shade), Some((low, high))) =
                (shade_of(shades.ranges, count), bins.range(bin))
            else {
                continue;
            };
            let place = Rect::from_min_max(
                pos2(left, geometry.y_of_value(high)),
                pos2(left + width, geometry.y_of_value(low)),
            );
            let color = shade_color(shades.background, shades.color, shade, shades.ranges.len());
            painter.rect_filled(place, 0.0, color);
        }
    }
}
