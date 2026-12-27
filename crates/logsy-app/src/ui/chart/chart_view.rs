//! One focusable plot of buckets, of time or of values: its axes, the marks
//! the caller draws, the selection and the cursor, and its name and value
//! for screen readers.

use std::ops::Range;

use eframe::egui::accesskit::{Live, Role};
use eframe::egui::{Id, Painter, Rect, Sense, StrokeKind, Ui, pos2, vec2};
use logsy_parser::UtcTimestamp;

use super::chart_axes::{axis_labels, draw_axes};
use super::chart_input::{read_keys, read_pointer};
use crate::ui::focus_mark::mark_focus;
use crate::ui::{Palette, sizes};
use crate::{ChartSelection, ChartWindow};

/// The values a chart's vertical axis spans.
#[derive(Clone, Copy, Debug)]
pub(in crate::ui) enum ValueAxis<'a> {
    /// Counts from 0 to the largest in view.
    Counts(u64),
    /// Numbers from the lowest to the highest in view, `None` without any;
    /// the unit, if any, is written after the top label.
    Numbers {
        span: Option<(f64, f64)>,
        unit: Option<&'a str>,
    },
}

/// What a chart's buckets are, along its horizontal axis.
#[derive(Clone, Copy)]
pub(in crate::ui) enum Across<'a> {
    /// Time buckets: the time of some buckets, the first in and the last
    /// out.
    Time(&'a dyn Fn(Range<usize>) -> Option<(UtcTimestamp, UtcTimestamp)>),
    /// Value bins of equal width: the lower edge of bin `index`,
    /// and after the last bin its upper edge; the unit, if any, is written
    /// where the time axis says UTC.
    Bins {
        edge: &'a dyn Fn(usize) -> Option<f64>,
        unit: Option<&'a str>,
    },
    /// Ranks from 1, each bucket one; "Rank" is written where the time axis
    /// says UTC.
    Ranks,
}

/// What a chart shows, besides its marks.
pub(in crate::ui) struct ChartContent<'a> {
    /// What screen readers call the plot.
    pub(in crate::ui) name: &'a str,
    /// The values in view, for the vertical axis.
    pub(in crate::ui) values: ValueAxis<'a>,
    /// What the buckets are.
    pub(in crate::ui) across: Across<'a>,
    /// What some buckets hold, in words.
    pub(in crate::ui) speak: &'a dyn Fn(Range<usize>) -> String,
    /// What the whole chart and the buckets in view hold, in words; asked
    /// only while a screen reader may read it.
    pub(in crate::ui) summary: &'a dyn Fn(Range<usize>) -> String,
}

/// Where the buckets in view and the values are on screen.
#[derive(Clone, Copy, Debug)]
pub(in crate::ui) struct ChartGeometry {
    /// The plot, without its axes.
    pub(in crate::ui) plot: Rect,
    /// The buckets in view.
    pub(in crate::ui) first: usize,
    pub(in crate::ui) len: usize,
    /// The values at the bottom and the top of the plot.
    pub(in crate::ui) low: f64,
    pub(in crate::ui) high: f64,
}

impl ChartGeometry {
    /// The left edge of bucket `index`.
    pub(in crate::ui) fn x_of(&self, index: usize) -> f32 {
        let offset = index.saturating_sub(self.first) as f32;
        self.plot.min.x + offset * self.bucket_width()
    }

    /// The width of one bucket; less than a pixel when many are in view.
    pub(in crate::ui) fn bucket_width(&self) -> f32 {
        self.plot.width() / self.len.max(1) as f32
    }

    /// The height of the count `value`.
    pub(in crate::ui) fn y_of(&self, value: u64) -> f32 {
        self.y_of_value(value as f64)
    }

    /// The height of `value`, kept inside the plot.
    pub(in crate::ui) fn y_of_value(&self, value: f64) -> f32 {
        // In halves, so that no span of floats overflows.
        let span = self.high / 2.0 - self.low / 2.0;
        let share = if span > 0.0 {
            (value / 2.0 - self.low / 2.0) / span
        } else {
            0.0
        };
        self.plot.max.y - (share.clamp(0.0, 1.0) as f32) * self.plot.height()
    }

    /// The place `share` of the way through bucket `index`, from 0 at its
    /// left edge to 1 at its right one.
    pub(in crate::ui) fn x_within(&self, index: usize, share: f64) -> f32 {
        self.x_of(index) + (share.clamp(0.0, 1.0) as f32) * self.bucket_width()
    }

    /// The bucket at `x`, if one is there.
    fn bucket_at(&self, x: f32) -> Option<usize> {
        if self.len == 0 || !(self.plot.min.x..=self.plot.max.x).contains(&x) {
            return None;
        }
        let offset = ((x - self.plot.min.x) / self.bucket_width()) as usize;
        Some(self.first + offset.min(self.len - 1))
    }
}

/// Draws a chart of `height` into `ui`: axes, `marks`, the stretch and the
/// cursor, and reads the keys and the pointer. Returns the bucket under the
/// pointer, whether the view or the selection changed, and where the chart
/// is, for a picture of it.
pub(in crate::ui) fn draw_chart(
    ui: &mut Ui,
    palette: &Palette,
    id: Id,
    height: f32,
    view: (&mut ChartWindow, &mut ChartSelection),
    content: &ChartContent<'_>,
    marks: impl FnOnce(&Painter, &ChartGeometry),
) -> (Option<usize>, bool, Rect) {
    let (window, selection) = view;
    let (area, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
    let plot = Rect::from_min_max(
        pos2(
            area.min.x + sizes::CHART_VALUE_AXIS,
            area.min.y + sizes::SPACE,
        ),
        pos2(
            area.max.x - sizes::SPACE,
            area.max.y - sizes::CHART_TIME_AXIS,
        ),
    );
    let response = ui.interact(plot, id, Sense::click_and_drag());
    let changed = read_keys(ui, &response, window, selection);
    let range = window.range();
    let labels = axis_labels(
        content.values,
        ticks(plot.height(), sizes::CHART_VALUE_STEP),
    );
    let (low, high) = match (labels.first(), labels.last()) {
        (Some((low, _)), Some((high, _))) if low < high => (*low, *high),
        _ => (0.0, 1.0),
    };
    let geometry = ChartGeometry {
        plot,
        first: range.start,
        len: range.len(),
        low,
        high,
    };
    let (hovered, picked) = read_pointer(&response, &|x| geometry.bucket_at(x), selection, window);
    let painter = ui.painter_at(area);
    draw_axes(&painter, palette, &geometry, area, (content, &labels));
    let clipped = ui.painter_at(plot);
    if let Some(stretch) = selection.stretch() {
        let band = Rect::from_x_y_ranges(
            geometry.x_of(stretch.start)..=geometry.x_of(stretch.end),
            plot.y_range(),
        );
        clipped.rect_filled(band, 0.0, palette.selection);
    }
    marks(&clipped, &geometry);
    if let Some(cursor) = selection.cursor().filter(|cursor| range.contains(cursor)) {
        let x = geometry.x_of(cursor);
        let place = Rect::from_x_y_ranges(x..=x + geometry.bucket_width().max(1.0), plot.y_range());
        clipped.rect_stroke(
            place,
            0.0,
            (sizes::THIN_LINE, palette.accent),
            StrokeKind::Inside,
        );
    }
    mark_focus(ui, &response, palette);
    let value = match selection.stretch() {
        Some(stretch) => (content.speak)(stretch),
        None => "No bucket is chosen: the arrow keys choose one.".to_owned(),
    };
    ui.ctx().accesskit_node_builder(id, |node| {
        node.set_role(Role::Figure);
        node.set_label(content.name);
        node.set_value(value);
        node.set_description((content.summary)(range.clone()));
        node.set_live(Live::Polite);
    });
    (hovered, changed || picked, area)
}

/// How many ticks fit in `room` with `each` for one, at least one.
pub(super) fn ticks(room: f32, each: f32) -> usize {
    ((room / each).floor() as usize).max(1)
}
