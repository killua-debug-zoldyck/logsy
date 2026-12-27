//! The row of choices under the Metrics chart: what it shows, what its
//! lines go through, and whose values a histogram or heatmap counts. Each is taken at
//! once; only a shape that needs the distributions reads again.

use eframe::egui::Ui;

use super::metrics_text::series_name;
use crate::ui::choice_row::draw_choice;
use crate::ui::{Palette, sizes};
use crate::{ActiveMetrics, MetricLine, MetricsShape};

/// What the user chose under the chart in this frame.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Chosen {
    pub(super) shape: Option<MetricsShape>,
    pub(super) line: Option<MetricLine>,
    pub(super) series: Option<usize>,
}

/// One row, wrapped where it does not fit, of the choices that fit what
/// `active` shows: its shape always, then what its lines go through, or
/// whose values the histogram or heatmap counts if there are several
/// series.
pub(super) fn draw_choices(ui: &mut Ui, palette: &Palette, active: &ActiveMetrics) -> Chosen {
    ui.horizontal_wrapped(|ui| choices(ui, palette, active))
        .inner
}

fn choices(ui: &mut Ui, palette: &Palette, active: &ActiveMetrics) -> Chosen {
    let shapes = MetricsShape::ALL.map(|shape| (shape, shape.name().to_owned()));
    let mut chosen = Chosen {
        shape: draw_choice(ui, palette, "Chart:", shapes, active.shape()),
        ..Chosen::default()
    };
    match active.shape() {
        MetricsShape::Lines => {
            ui.add_space(sizes::SPACE);
            let lines = MetricLine::ALL.map(|line| (line, line.name().to_owned()));
            chosen.line = draw_choice(ui, palette, "Draw:", lines, active.line());
        }
        MetricsShape::Histogram | MetricsShape::Heatmap if active.series().len() > 1 => {
            ui.add_space(sizes::SPACE);
            let names = active.series().iter().map(series_name).enumerate();
            chosen.series = draw_choice(ui, palette, "Values of:", names, active.shown_series());
        }
        MetricsShape::Histogram | MetricsShape::Heatmap => {}
    }
    chosen
}
