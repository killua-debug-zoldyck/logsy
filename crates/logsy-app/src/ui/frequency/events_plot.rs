//! The plot of the Events chart, as a strip or expanded, and what is under
//! it: the legend and the numbers of the chosen buckets when expanded, then
//! the bar with what to do with them. Choosing reads no file.

use std::ops::Range;

use eframe::egui::{Id, Key, Modifiers, Rect, ScrollArea, Ui, vec2};

use super::frequency_marks::{draw_marks, legend, top};
use super::frequency_text::{counted, numbers, under_pointer};
use crate::ui::chart::{
    Across, ChartAction, ChartContent, ValueAxis, draw_chart, draw_chart_actions, draw_legend,
    summary,
};
use crate::ui::{Palette, sizes};
use crate::{ActiveFrequency, Workbench};

/// The plot's id, which Ctrl+E gives the keyboard.
pub(super) fn plot_id() -> Id {
    Id::unique("events chart")
}

/// What the plot did in this frame.
pub(super) struct Plotted {
    /// What was asked for the chosen buckets, with them.
    pub(super) action: Option<(ChartAction, Range<usize>)>,
    /// The bucket under the pointer.
    pub(super) hovered: Option<usize>,
    /// Where the chart and its legend are, for a picture of them.
    pub(super) picture: Rect,
}

/// Draws the plot of `active` into the rest of `ui`, `expanded` or as a
/// strip, with `query` the text of the query counted. `hovered` was under
/// the pointer in the frame before.
pub(super) fn draw_plot(
    ui: &mut Ui,
    palette: &Palette,
    workbench: &mut Workbench,
    expanded: bool,
    hovered: Option<usize>,
) -> Option<Plotted> {
    let query = workbench.frequency_choice().query.as_ref();
    let query = query.map(|query| query.text.clone());
    let going = workbench.is_going_to_first_event();
    let active = workbench.frequency_mut()?;
    active.frequency()?;
    let rows = if expanded { 4.0 } else { 3.0 };
    let below = (rows * sizes::CONTROL_HEIGHT).min(ui.available_height() / 2.0);
    let height = (ui.available_height() - below).max(sizes::EVENTS_PLOT_MIN);
    let width = ui.available_width();
    let side = expanded && width >= sizes::CHART_SIDE_WINDOW;
    let mut window = *active.window();
    let mut selection = *active.selection();
    let shown = &*active;
    let lines = selection.stretch().map_or_else(
        || vec!["Choose a bucket with the arrow keys or a click to see its numbers.".to_owned()],
        |stretch| numbers(shown, stretch, query.as_deref()),
    );
    let plot_width = if side {
        width - sizes::CHART_SIDE
    } else {
        width
    };
    let (now, changed, area) = ui
        .horizontal(|ui| {
            let drawn = ui
                .allocate_ui(vec2(plot_width, height), |ui| {
                    plot(
                        ui,
                        palette,
                        shown,
                        query.as_deref(),
                        height,
                        (&mut window, &mut selection),
                    )
                })
                .inner;
            if side {
                side_numbers(ui, &lines, height);
            }
            drawn
        })
        .inner;
    let entered = ui.memory(|memory| memory.has_focus(plot_id()))
        && ui.input_mut(|input| input.consume_key(Modifiers::NONE, Key::Enter));
    let pointer = now.and_then(|bucket| under_pointer(shown, bucket));
    let entries = legend(palette, shown.has_query());
    let mut action = None;
    let mut picture = area;
    ScrollArea::vertical()
        .id_salt("below the events chart")
        // No more than is left, also when it scrolls, so that it does not
        // run under the log in a small window.
        .max_height(below.min(ui.available_height()))
        .min_scrolled_height(below.min(ui.available_height()))
        .auto_shrink([false, true])
        .show(ui, |ui| {
            if expanded {
                picture = area.union(draw_legend(ui, palette, &entries));
            }
            if !side {
                ui.horizontal_wrapped(|ui| {
                    for line in &lines {
                        ui.label(line);
                    }
                });
            }
            let lists = ["List these events".to_owned()];
            let chosen = selection.stretch().is_some();
            action = draw_chart_actions(ui, palette, &lists, (chosen, true));
            if going {
                ui.label("Looking for the first of these events in the log…");
            }
            if let Some(pointer) = &pointer {
                ui.label(pointer);
            }
        });
    if entered {
        action = Some(ChartAction::List(0));
    }
    if let Some(active) = workbench.frequency_mut() {
        *active.window_mut() = window;
        *active.selection_mut() = selection;
    }
    if changed || now != hovered {
        ui.ctx().request_repaint();
    }
    Some(Plotted {
        action: action.zip(selection.stretch()),
        hovered: now,
        picture,
    })
}

/// The plot itself. Returns the bucket under the pointer, whether the view
/// or the selection changed, and where it is.
fn plot(
    ui: &mut Ui,
    palette: &Palette,
    shown: &ActiveFrequency,
    query: Option<&str>,
    height: f32,
    view: (&mut crate::ChartWindow, &mut crate::ChartSelection),
) -> (Option<usize>, bool, Rect) {
    let time_of = |buckets| {
        let range = shown.time_range(buckets)?;
        Some((range.start(), range.end()))
    };
    let speak = |buckets| numbers(shown, buckets, query).join(". ");
    let sum_up = |buckets| summary(&counted(shown), &numbers(shown, buckets, query));
    let content = ChartContent {
        name: "Events per time bucket",
        values: ValueAxis::Counts(top(shown)),
        across: Across::Time(&time_of),
        speak: &speak,
        summary: &sum_up,
    };
    draw_chart(
        ui,
        palette,
        plot_id(),
        height,
        view,
        &content,
        |painter, geometry| {
            draw_marks(painter, palette, geometry, shown);
        },
    )
}

/// The numbers of the chosen buckets beside the plot.
fn side_numbers(ui: &mut Ui, lines: &[String], height: f32) {
    ui.vertical(|ui| {
        ui.set_width(sizes::CHART_SIDE - sizes::SPACE);
        ScrollArea::vertical()
            .id_salt("beside the events chart")
            .max_height(height)
            .auto_shrink([false, true])
            .show(ui, |ui| {
                for line in lines {
                    ui.label(line);
                }
            });
    });
}
