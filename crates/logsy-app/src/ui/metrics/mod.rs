//! The Metrics tab: a bar with how far reading is, the notes, the
//! form of the metrics and what is drawn of them, then the chart of their
//! lines, its legend, how the lines are made, and the values of the chosen
//! buckets; or the histogram or heatmap of one series.

mod distribution_below;
mod heatmap_shades;
mod heatmap_text;
mod heatmap_view;
mod histogram_text;
mod histogram_view;
mod metrics_bar;
mod metrics_choices;
mod metrics_form;
mod metrics_marks;
mod metrics_text;

use std::ops::Range;

use eframe::egui::{Frame, Id, Label, Margin, Rect, ScrollArea, Sense, Ui};

use self::heatmap_view::draw_heatmap;
use self::histogram_view::draw_histogram;
use self::metrics_bar::draw_bar;
use self::metrics_choices::{Chosen, draw_choices};
use self::metrics_form::MetricsForm;
use self::metrics_marks::{draw_marks, legend};
use self::metrics_text::{drawn, notes, numbers, read, under_pointer};
use super::chart::{
    Across, ChartAction, ChartContent, ChartExportView, Done, ValueAxis, draw_chart,
    draw_chart_actions, draw_lacking, draw_legend, filter_timeline, picture_buckets, safe, summary,
};
use super::focus_mark::follow_focus;
use super::{Palette, sizes};
use crate::{ExportedChart, MetricsShape, Workbench};

/// What the user asks for in the Metrics tab that the window does.
#[derive(Clone, Debug)]
pub(super) struct Asked {
    pub(super) chooses_sources: bool,
    /// The setup drawer of this source was asked for.
    pub(super) sets_up: Option<logsy_model::SourceId>,
    /// Records of the chart were asked for: the list shows them.
    pub(super) lists_records: bool,
    /// Why what was asked was not done.
    pub(super) notice: Option<String>,
}

/// What is on screen of the Metrics tab, besides the state itself.
#[derive(Default)]
pub(super) struct MetricsView {
    form: MetricsForm,
    /// The bucket that was under the pointer in the frame before.
    hovered: Option<usize>,
    export: ChartExportView,
    /// Where the chart and its legend were in the frame before, for a
    /// picture of them; `None` if it was not drawn.
    picture: Option<Rect>,
}

impl MetricsView {
    /// Draws the tab into the rest of `ui`. Returns what the user asks of the
    /// rest of the window.
    pub(super) fn draw(
        &mut self,
        ui: &mut Ui,
        palette: &Palette,
        workbench: &mut Workbench,
    ) -> Asked {
        let margin = Margin::symmetric((2.0 * sizes::SPACE) as i8, sizes::SPACE as i8);
        let frame = Frame::new().fill(palette.surface).inner_margin(margin);
        let height = ui.available_height();
        // What is above the chart takes what the chart does not keep, and
        // scrolls in that, the bar too: a small window keeps the chart. The
        // form with Chart fits in what is left of a window of usual size.
        let kept = (height * sizes::CHART_SHARE).max(sizes::CHART_MIN);
        let room = (height - kept).max(sizes::CONTROL_HEIGHT);
        let mut sets_up = None;
        let asked = frame.show(ui, |ui| {
            ui.set_width(ui.available_width());
            ScrollArea::vertical()
                .id_salt("above the metrics chart")
                .max_height(room)
                .min_scrolled_height(sizes::CONTROL_HEIGHT)
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    let asked = draw_bar(ui, palette, workbench);
                    if let Some(active) = workbench.metrics() {
                        sets_up = draw_lacking(ui, palette, active.lacking());
                        for line in notes(active) {
                            note(ui, palette, &line);
                        }
                    }
                    // Above the chart, where a small window has room for it;
                    // the picture is of the chart as it was drawn last. The
                    // numbers exported are those of the lines.
                    let shape = workbench.metrics().map(|active| active.shape());
                    if let Some(part) = self.picture.filter(|_| shape == Some(MetricsShape::Lines))
                    {
                        let chart = (ExportedChart::Metrics, part);
                        self.export
                            .draw(ui, palette, workbench, chart, |workbench, stamp| {
                                let Some(active) = workbench.metrics() else {
                                    return String::new();
                                };
                                let mut words = drawn(active);
                                if words.is_empty() {
                                    words.push("Every value in view is drawn.".to_owned());
                                }
                                words.push(picture_buckets(
                                    active.window().range(),
                                    stamp.buckets(),
                                ));
                                words.join(" ")
                            });
                    }
                    self.form.draw(ui, palette, workbench);
                    asked
                })
                .inner
        });
        let asked = asked.inner;
        if asked.reads {
            workbench.chart_metrics_now();
        }
        if asked.cancels {
            workbench.cancel_metrics();
        }
        if asked.reads || asked.cancels {
            ui.ctx().request_repaint();
        }
        let shape = workbench.metrics().map(|active| active.shape());
        // The chart and its numbers line up with the form above them.
        let beside = Margin::symmetric((2.0 * sizes::SPACE) as i8, 0);
        let (chosen, action) = Frame::new()
            .inner_margin(beside)
            .show(ui, |ui| match shape {
                Some(MetricsShape::Histogram | MetricsShape::Heatmap) => {
                    self.picture = None;
                    let hovered = &mut self.hovered;
                    let chosen = workbench.metrics_mut().map(|active| match active.shape() {
                        MetricsShape::Heatmap => draw_heatmap(ui, palette, active, hovered),
                        MetricsShape::Histogram | MetricsShape::Lines => {
                            draw_histogram(ui, palette, active, hovered)
                        }
                    });
                    (chosen.unwrap_or_default(), None)
                }
                Some(MetricsShape::Lines) | None => self.draw_chart(ui, palette, workbench),
            })
            .inner;
        take(ui, workbench, chosen);
        let done = action.map(|(action, buckets)| act(workbench, action, buckets));
        Asked {
            chooses_sources: asked.chooses_sources,
            sets_up,
            lists_records: done.as_ref().is_some_and(|done| done.lists),
            notice: done.and_then(|done| done.notice),
        }
    }

    /// Draws the chart of the lines and what is under it. Returns what was
    /// chosen under it, and what was asked for the chosen buckets, with them.
    fn draw_chart(
        &mut self,
        ui: &mut Ui,
        palette: &Palette,
        workbench: &mut Workbench,
    ) -> (Chosen, Option<(ChartAction, Range<usize>)>) {
        self.picture = None;
        let Some(active) = workbench.metrics_mut() else {
            return (Chosen::default(), None);
        };
        if active.series().is_empty() || active.bucket_count() == 0 {
            return (Chosen::default(), None);
        }
        // A line more for each series' values, and one for the actions.
        let lines = (active.series().len() + 1) as f32 * sizes::CONTROL_HEIGHT;
        let below =
            (sizes::CHART_BELOW + lines).min(ui.available_height() * sizes::CHART_BELOW_SHARE);
        let height = (ui.available_height() - below).max(sizes::CONTROL_HEIGHT);
        let span = active.span_in_view(active.line());
        let unit = active.common_unit().flatten().map(|unit| unit.symbol());
        let mut window = *active.window();
        let mut selection = *active.selection();
        let shown = &*active;
        let time_of = |buckets| {
            let range = shown.time_range(buckets)?;
            Some((range.start(), range.end()))
        };
        let speak = |buckets| numbers(shown, buckets).join(". ");
        let sum_up = |buckets| summary(&read(shown), &numbers(shown, buckets));
        let content = ChartContent {
            name: "Metrics per time bucket",
            values: ValueAxis::Numbers { span, unit },
            across: Across::Time(&time_of),
            speak: &speak,
            summary: &sum_up,
        };
        let id = Id::unique("metrics chart");
        let (hovered, changed, area) = draw_chart(
            ui,
            palette,
            id,
            height,
            (&mut window, &mut selection),
            &content,
            |painter, geometry| draw_marks(painter, palette, geometry, shown),
        );
        let lines = selection.stretch().map_or_else(
            || vec!["Choose a bucket with the arrow keys or a click to see its values.".to_owned()],
            |stretch| numbers(shown, stretch),
        );
        let pointer = hovered.and_then(|bucket| under_pointer(shown, bucket));
        let legend = legend(shown);
        let how = drawn(shown);
        let lists: Vec<_> = shown
            .series()
            .iter()
            .map(|one| format!("List the records of {}", safe(one.name())))
            .collect();
        let mut chosen = Chosen::default();
        let mut action = None;
        let mut picture = None;
        ScrollArea::vertical()
            .id_salt("below the metrics chart")
            // No more than is left, also when it scrolls, so that it does
            // not run under the status bar in a small window.
            .max_height(below.min(ui.available_height()))
            .min_scrolled_height(below.min(ui.available_height()))
            .auto_shrink([false, true])
            .show(ui, |ui| {
                // First under the chart, so that it is beside what it changes.
                chosen = draw_choices(ui, palette, shown);
                let legend = draw_legend(ui, palette, &legend);
                for line in how.iter().chain(&lines) {
                    note(ui, palette, line);
                }
                // After the values they act on.
                let has_choice = selection.stretch().is_some();
                action = draw_chart_actions(ui, palette, &lists, (has_choice, false));
                if let Some(pointer) = &pointer {
                    ui.label(pointer);
                }
                picture = Some(area.union(legend));
            });
        self.picture = picture;
        if let Some(active) = workbench.metrics_mut() {
            *active.window_mut() = window;
            *active.selection_mut() = selection;
        }
        if changed || hovered != self.hovered {
            self.hovered = hovered;
            ui.ctx().request_repaint();
        }
        (chosen, action.zip(selection.stretch()))
    }
}

/// Takes what was chosen under the chart.
fn take(ui: &Ui, workbench: &mut Workbench, chosen: Chosen) {
    if let Some(shape) = chosen.shape {
        workbench.set_metrics_shape(shape);
    }
    if let Some(active) = workbench.metrics_mut() {
        if let Some(line) = chosen.line {
            active.set_line(line);
        }
        if let Some(series) = chosen.series {
            active.show_series(series);
        }
    }
    if chosen.shape.is_some() || chosen.line.is_some() || chosen.series.is_some() {
        ui.ctx().request_repaint();
    }
}

/// Does `action` for `buckets` of the Metrics chart.
fn act(workbench: &mut Workbench, action: ChartAction, buckets: Range<usize>) -> Done {
    match action {
        ChartAction::List(series) => {
            workbench.list_series_records(series, buckets);
            Done::listed()
        }
        ChartAction::FilterTimeline => {
            let time = workbench.metrics().and_then(|one| one.time_range(buckets));
            filter_timeline(workbench, time)
        }
        // Not drawn for this chart.
        ChartAction::GoTo => Done::default(),
    }
}

/// One note, which the keyboard reaches so that it scrolls into view.
fn note(ui: &mut Ui, palette: &Palette, text: &str) {
    let label = ui.add(Label::new(text).sense(Sense::hover()));
    follow_focus(ui, &label, palette);
}
