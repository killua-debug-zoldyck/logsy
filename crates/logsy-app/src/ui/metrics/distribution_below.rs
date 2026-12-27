//! What is under the histogram or the heatmap of a series: the choices
//! first, beside what they change, then the legend, the words and the cell
//! or bin under the pointer, scrolling in what is left.

use eframe::egui::{ScrollArea, Ui};

use super::metrics_choices::{Chosen, draw_choices};
use super::note;
use crate::ActiveMetrics;
use crate::ui::Palette;
use crate::ui::chart::{LegendEntry, draw_legend};

/// What is written under the chart.
pub(super) struct Below<'b> {
    /// The most height it takes.
    pub(super) height: f32,
    pub(super) legend: &'b [LegendEntry],
    pub(super) lines: &'b [String],
    pub(super) under_pointer: Option<&'b str>,
}

/// Draws `below` for `active`. Returns what was chosen.
pub(super) fn draw_below(
    ui: &mut Ui,
    palette: &Palette,
    active: &ActiveMetrics,
    below: &Below<'_>,
) -> Chosen {
    let height = below.height.min(ui.available_height());
    let mut chosen = Chosen::default();
    ScrollArea::vertical()
        .id_salt("below the metrics distribution")
        .max_height(height)
        .min_scrolled_height(height)
        .auto_shrink([false, true])
        .show(ui, |ui| {
            chosen = draw_choices(ui, palette, active);
            if !below.legend.is_empty() {
                draw_legend(ui, palette, below.legend);
            }
            for line in below.lines {
                note(ui, palette, line);
            }
            if let Some(under) = below.under_pointer {
                ui.label(under);
            }
        });
    chosen
}
