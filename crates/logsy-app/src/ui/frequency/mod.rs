//! The Events chart above the log (UI redesign phase 7): a header
//! with how far the count is, what it leaves out and what to do; as a strip,
//! the plot and the bar with what to do with the chosen buckets; expanded,
//! also its options, Range… and Export…, the legend and the numbers, or the
//! top occurrences of a field. A splitter under it sets its height.

mod area_header;
mod area_size;
mod area_splitter;
mod events_plot;
mod frequency_marks;
mod frequency_options;
mod frequency_text;
mod range_form;
mod top_values_text;
mod top_values_view;

use std::ops::Range;

use eframe::egui::accesskit::Toggled;
use eframe::egui::{Button, Frame, Label, Margin, Rect, ScrollArea, Sense, Ui, UiBuilder, vec2};

use self::area_header::draw_header;
use self::area_size::AreaSize;
use self::area_splitter::draw_splitter;
use self::events_plot::{draw_plot, plot_id};
use self::frequency_options::OptionsForm;
use self::frequency_text::{drawn, notes};
use self::range_form::RangeForm;
use self::top_values_view::draw_top_values;
use super::chart::{
    ChartAction, ChartExportView, Done, draw_lacking, filter_timeline, picture_buckets,
};
use super::choice_row::draw_choice;
use super::focus_mark::follow_focus;
use super::{Palette, sizes};
use crate::{ExportedChart, FrequencyChoice, FrequencyShape, Workbench};

/// What the user asks for in the Events chart that the window does.
#[derive(Clone, Debug, Default)]
pub(super) struct Asked {
    pub(super) chooses_sources: bool,
    /// The setup drawer of this source was asked for.
    pub(super) sets_up: Option<logsy_model::SourceId>,
    /// Records of the chart were asked for: the list shows them.
    pub(super) lists_records: bool,
    /// Why what was asked was not done.
    pub(super) notice: Option<String>,
}

/// What opens under the toolbar of the expanded chart.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Popover {
    Range,
    Export,
}

/// What is on screen of the Events chart, besides the state itself; for the
/// session only.
#[derive(Default)]
pub(super) struct FrequencyView {
    size: AreaSize,
    options: OptionsForm,
    range: RangeForm,
    /// Which of Range… and Export… is open.
    open: Option<Popover>,
    /// The bucket that was under the pointer in the frame before.
    hovered: Option<usize>,
    export: ChartExportView,
    /// Where the chart and its legend were in the frame before, for a
    /// picture of them; `None` if it was not drawn.
    picture: Option<Rect>,
    /// The keyboard goes to the chart in the next frame.
    focus: bool,
    /// How tall the strip's content was in the frame before.
    fit: Option<f32>,
}

impl FrequencyView {
    /// Gives the chart the keyboard in the next frame, or the button that
    /// expands it while there is no plot yet.
    pub(super) fn focus(&mut self) {
        self.focus = true;
    }

    /// Draws the area and its splitter at the top of `ui`, leaving the log
    /// below at least `log`. Returns what the user asks of the rest of the
    /// window.
    pub(super) fn draw(
        &mut self,
        ui: &mut Ui,
        palette: &Palette,
        workbench: &mut Workbench,
        log: f32,
    ) -> Asked {
        // The area and the splitter are each followed by a gap.
        let gaps = 2.0 * ui.spacing().item_spacing.y;
        let room = ui.available_height();
        let height = self.size.height(room, log + gaps, self.fit);
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
        // A strip that fits lays out in all the room it could have, so that
        // what it holds sets its height, and is cut to the height it has.
        let fits = self.size.fits();
        let most = self.size.height(room, log + gaps, Some(f32::INFINITY));
        let laid_out = if fits {
            Rect::from_min_size(rect.min, vec2(rect.width(), most))
        } else {
            rect
        };
        let mut inside = ui.new_child(UiBuilder::new().max_rect(laid_out));
        inside.set_clip_rect(rect.intersect(ui.clip_rect()));
        let margin = Margin::symmetric((2.0 * sizes::SPACE) as i8, sizes::SPACE as i8);
        let frame = Frame::new().fill(palette.surface).inner_margin(margin);
        let shown = frame.show(&mut inside, |ui| {
            if fits {
                ui.set_min_width(ui.available_width());
            } else {
                ui.set_min_size(ui.available_size());
            }
            self.draw_inside(ui, palette, workbench)
        });
        if fits {
            // The strip is as tall as what it drew, from the next frame on.
            let drawn = shown.response.rect.height();
            if self.fit.is_none_or(|fit| (fit - drawn).abs() > 0.5) {
                self.fit = Some(drawn);
                ui.ctx().request_repaint();
            }
        }
        let asked = shown.inner;
        let by = draw_splitter(ui, palette, height);
        if by != 0.0 {
            self.size.grow(height, by);
            ui.ctx().request_repaint();
        }
        asked
    }

    fn draw_inside(&mut self, ui: &mut Ui, palette: &Palette, workbench: &mut Workbench) -> Asked {
        let expanded = self.size.is_expanded();
        let room = ui.available_height();
        // Without counts or top values there is nothing under the header and
        // its notes, which take all the room.
        let shape = workbench.frequency().map(|active| active.shape());
        let top_values = expanded && shape == Some(FrequencyShape::TopValues);
        let counted = workbench
            .frequency()
            .is_some_and(|one| one.frequency().is_some());
        // The header first: with less room than a plot needs, it is all
        // there is, and it scrolls (#77).
        let least = sizes::EVENTS_PLOT_MIN + 2.0 * sizes::CONTROL_HEIGHT;
        let header_only = room < least + sizes::CONTROL_HEIGHT || !(counted || top_values);
        // Expanded, the chart keeps a share, and its options scroll above it.
        let kept = if expanded && !header_only {
            // Not header only: there is room for `least` and a control.
            (room * sizes::EVENTS_PLOT_SHARE).clamp(least, room - sizes::CONTROL_HEIGHT)
        } else {
            least
        };
        let above = if header_only { room } else { room - kept };
        let plot_drawn = !header_only && self.picture.is_some();
        let focus_size = std::mem::take(&mut self.focus) && {
            if plot_drawn {
                ui.memory_mut(|memory| memory.request_focus(plot_id()));
            }
            !plot_drawn
        };
        let mut asked = Asked::default();
        let header = ScrollArea::vertical()
            .id_salt("above the events chart")
            .max_height(above)
            .min_scrolled_height(above.min(sizes::CONTROL_HEIGHT))
            .auto_shrink([false, true])
            .show(ui, |ui| {
                let header = draw_header(ui, palette, workbench, expanded, focus_size);
                if expanded {
                    self.draw_toolbar(ui, palette, workbench);
                }
                if let Some(active) = workbench.frequency() {
                    asked.sets_up = draw_lacking(ui, palette, active.lacking());
                    for line in notes(active) {
                        note(ui, palette, &line);
                    }
                }
                header
            })
            .inner;
        if header.counts {
            workbench.count_now();
        }
        if header.cancels {
            workbench.cancel_count();
        }
        if header.resizes {
            self.size.toggle();
        }
        if header.hides {
            workbench.hide_frequency();
        }
        asked.chooses_sources = header.chooses_sources;
        if header.counts || header.cancels || header.resizes || header.hides {
            ui.ctx().request_repaint();
        }
        if header_only {
            self.picture = None;
            return asked;
        }
        let action = if top_values {
            self.picture = None;
            let field = workbench.frequency_choice().top_field.clone();
            if let Some(active) = workbench.frequency_mut() {
                draw_top_values(ui, palette, active, field.as_deref(), &mut self.hovered);
            }
            None
        } else {
            let plotted = draw_plot(ui, palette, workbench, expanded, self.hovered);
            self.picture = plotted.as_ref().map(|plotted| plotted.picture);
            self.hovered = plotted.as_ref().and_then(|plotted| plotted.hovered);
            plotted.and_then(|plotted| plotted.action)
        };
        if let Some((action, buckets)) = action {
            let done = act(workbench, action, buckets);
            asked.lists_records = done.lists;
            asked.notice = done.notice;
            ui.ctx().request_repaint();
        }
        asked
    }

    /// What the expanded chart shows and counts, where in time, Range… and
    /// Export….
    fn draw_toolbar(&mut self, ui: &mut Ui, palette: &Palette, workbench: &mut Workbench) {
        self.options.draw(ui, palette, workbench);
        let choice = workbench.frequency_choice().clone();
        let active = workbench.frequency();
        let in_view = active.and_then(|active| active.time_range(active.window().range()));
        let mut new = None;
        ui.horizontal_wrapped(|ui| {
            draw_shape_choice(ui, palette, workbench);
            let this = ui.add_enabled(in_view.is_some(), Button::new("Count this range"));
            follow_focus(ui, &this, palette);
            if this.clicked() {
                new = Some(FrequencyChoice {
                    range: in_view,
                    ..choice.clone()
                });
            }
            let whole = ui.add_enabled(choice.range.is_some(), Button::new("Whole time"));
            follow_focus(ui, &whole, palette);
            if whole.clicked() {
                new = Some(FrequencyChoice {
                    range: None,
                    ..choice.clone()
                });
            }
            self.toggle(ui, palette, Popover::Range, "Range…", true);
            let shape = workbench.frequency().map(|active| active.shape());
            let events = shape == Some(FrequencyShape::Events);
            self.toggle(ui, palette, Popover::Export, "Export…", events);
        });
        let shape = workbench.frequency().map(|active| active.shape());
        let events = shape == Some(FrequencyShape::Events);
        if let Some(new) = new {
            workbench.set_frequency_choice(new);
            ui.ctx().request_repaint();
        }
        match self.open {
            Some(Popover::Range) => {
                Frame::group(ui.style()).show(ui, |ui| self.range.draw(ui, palette, workbench));
            }
            Some(Popover::Export) if events => {
                let Some(part) = self.picture else {
                    ui.label(
                        "The chart has no room to be drawn: make the window taller to export it.",
                    );
                    return;
                };
                Frame::group(ui.style()).show(ui, |ui| {
                    ui.label("Exports the chosen buckets, or the buckets in view.");
                    let chart = (ExportedChart::Events, part);
                    self.export
                        .draw(ui, palette, workbench, chart, |workbench, stamp| {
                            let Some(active) = workbench.frequency() else {
                                return String::new();
                            };
                            let shows = picture_buckets(active.window().range(), stamp.buckets());
                            format!("{} {shows}", drawn(active))
                        });
                });
            }
            Some(Popover::Export) | None => {}
        }
    }

    /// A button that opens `popover` under the toolbar, or closes it.
    fn toggle(&mut self, ui: &mut Ui, palette: &Palette, popover: Popover, name: &str, can: bool) {
        let is_open = self.open == Some(popover);
        let button = ui.add_enabled(can, Button::selectable(is_open, name));
        ui.ctx().accesskit_node_builder(button.id, |node| {
            node.set_expanded(is_open);
            node.set_toggled(if is_open {
                Toggled::True
            } else {
                Toggled::False
            });
        });
        follow_focus(ui, &button, palette);
        if button.clicked() {
            self.open = (!is_open).then_some(popover);
            ui.ctx().request_repaint();
        }
    }
}

/// Does `action` for `buckets` of the Events chart.
fn act(workbench: &mut Workbench, action: ChartAction, buckets: Range<usize>) -> Done {
    match action {
        ChartAction::GoTo => {
            workbench.go_to_first_event(buckets);
            Done::default()
        }
        ChartAction::List(_) => {
            workbench.list_event_records(buckets);
            Done::listed()
        }
        ChartAction::FilterTimeline => {
            let time = workbench
                .frequency()
                .and_then(|one| one.time_range(buckets));
            filter_timeline(workbench, time)
        }
    }
}

/// What the chart shows, chosen at once: nothing is counted again.
fn draw_shape_choice(ui: &mut Ui, palette: &Palette, workbench: &mut Workbench) {
    let Some(active) = workbench.frequency_mut() else {
        return;
    };
    let shapes = FrequencyShape::ALL.map(|shape| (shape, shape.name().to_owned()));
    let now = active.shape();
    let chosen = draw_choice(ui, palette, "Chart:", shapes, now);
    if let Some(shape) = chosen {
        active.set_shape(shape);
        ui.ctx().request_repaint();
    }
}

/// One note, which the keyboard reaches so that it scrolls into view.
fn note(ui: &mut Ui, palette: &Palette, text: &str) {
    let label = ui.add(Label::new(text).sense(Sense::hover()));
    follow_focus(ui, &label, palette);
}
