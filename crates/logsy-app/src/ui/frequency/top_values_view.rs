//! The top occurrences of a field in the expanded Events chart: a bar per
//! value, most frequent first, in the shared chart view, then the exact
//! totals, the sources without the field and the chosen values in words.

use eframe::egui::{Color32, Id, Painter, Rect, ScrollArea, Ui, pos2};
use logsy_model::SourceId;

use super::frequency_text::safe;
use super::note;
use super::top_values_text::{
    ASK, WHATEVER_TIME, not_counted, not_defined, not_shown, ranks_text, totals,
};
use crate::ui::chart::{
    Across, ChartContent, ChartGeometry, ValueAxis, draw_chart, series_color, summary,
};
use crate::ui::{Palette, sizes};
use crate::{ActiveFrequency, ChartSelection, ChartWindow, TopOccurrences};

/// Lines of text under the bars: the totals, what is not shown, the time
/// they cover, and the chosen values.
const LINES_BELOW: f32 = 4.0;

/// Draws the top occurrences that `active` counted for `field`, if it was
/// given, into the rest of `ui`, and what is under them; without them, how
/// to ask for them or why there are none. `hovered` is the rank that was
/// under the pointer in the frame before.
pub(super) fn draw_top_values(
    ui: &mut Ui,
    palette: &Palette,
    active: &mut ActiveFrequency,
    field: Option<&str>,
    hovered: &mut Option<usize>,
) {
    let below =
        (sizes::CHART_BELOW + LINES_BELOW * sizes::CONTROL_HEIGHT).min(ui.available_height() / 3.0);
    let (mut window, mut selection) = active.ranks_view();
    let shown = &*active;
    let labels: Vec<_> = shown
        .counted_sources()
        .map(|(source, label)| (source, label.to_owned()))
        .collect();
    let label_of = |source| {
        let label = labels.iter().find(|(one, _)| *one == source);
        label.map_or_else(String::new, |(_, label)| label.clone())
    };
    let mut lines = Vec::new();
    let mut under = None;
    let mut changed = false;
    match (shown.top(), field) {
        (Some(Ok(top)), _) if !top.values().entries().is_empty() => {
            let height = (ui.available_height() - below).max(sizes::CONTROL_HEIGHT);
            let (pointer, moved) = draw_bars(
                ui,
                palette,
                (top, height),
                (&mut window, &mut selection),
                &label_of,
            );
            changed = moved || pointer != *hovered;
            *hovered = pointer;
            lines.push(totals(top));
            lines.push(not_shown(top));
            lines.extend(not_defined(top));
            lines.push(WHATEVER_TIME.to_owned());
            lines.push(selection.stretch().map_or_else(
                || "Choose a value with the arrow keys or a click to see its count.".to_owned(),
                |stretch| ranks_text(top, stretch, &label_of),
            ));
            under = pointer.map(|rank| {
                let words = ranks_text(top, rank..rank + 1, &label_of);
                format!("Under the pointer: {words}")
            });
        }
        (Some(Ok(top)), _) => {
            lines.push(totals(top));
            lines.extend(not_defined(top));
        }
        (Some(Err(why)), Some(field)) => lines.push(not_counted(field, why)),
        (Some(Err(why)), None) => lines.push(not_counted("the field", why)),
        (None, _) => lines.push(ASK.to_owned()),
    }
    let height = below.min(ui.available_height());
    ScrollArea::vertical()
        .id_salt("below the top values")
        .max_height(height)
        .min_scrolled_height(height)
        .auto_shrink([false, true])
        .show(ui, |ui| {
            for line in &lines {
                note(ui, palette, line);
            }
            if let Some(under) = &under {
                ui.label(under);
            }
        });
    active.set_ranks_view(window, selection);
    if changed {
        ui.ctx().request_repaint();
    }
}

/// The bars of `top` in a plot of `height`, with the ranks in view and
/// those chosen. Returns the rank under the pointer and whether the view or
/// the choice changed.
fn draw_bars(
    ui: &mut Ui,
    palette: &Palette,
    (top, height): (&TopOccurrences, f32),
    view: (&mut ChartWindow, &mut ChartSelection),
    label_of: &dyn Fn(SourceId) -> String,
) -> (Option<usize>, bool) {
    let entries = top.values().entries();
    let (window, _) = &view;
    let highest = window
        .range()
        .filter_map(|rank| entries.get(rank).map(|one| one.count))
        .max()
        .unwrap_or(0);
    let speak = |ranks| ranks_text(top, ranks, label_of);
    let whole = format!("{} {}", totals(top), not_shown(top));
    let sum_up = |ranks| summary(&whole, &[ranks_text(top, ranks, label_of)]);
    let name = format!("Top values of {}", safe(top.field()));
    let content = ChartContent {
        name: &name,
        values: ValueAxis::Counts(highest),
        across: Across::Ranks,
        speak: &speak,
        summary: &sum_up,
    };
    let color = series_color(palette, 0);
    let (pointer, changed, _) = draw_chart(
        ui,
        palette,
        Id::unique("top values"),
        height,
        view,
        &content,
        |painter, geometry| draw_marks(painter, geometry, top, color),
    );
    (pointer, changed)
}

/// A bar per rank in view, as high as its count.
fn draw_marks(painter: &Painter, geometry: &ChartGeometry, top: &TopOccurrences, color: Color32) {
    let width = geometry.bucket_width();
    let gap = if width >= 4.0 { 1.0 } else { 0.0 };
    for rank in geometry.first..geometry.first + geometry.len {
        let Some(entry) = top.values().entries().get(rank) else {
            continue;
        };
        let left = geometry.x_of(rank);
        let right = (left + width - gap).max(left + 1.0);
        let place = Rect::from_min_max(
            pos2(left, geometry.y_of(entry.count)),
            pos2(right, geometry.y_of(0)),
        );
        painter.rect_filled(place, 0.0, color);
    }
}
