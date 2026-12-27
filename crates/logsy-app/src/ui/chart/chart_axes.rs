//! The axes of a chart: counts from 0 or numbers on the left, round UTC
//! times, the edges of value bins or ranks below.

use std::ops::Range;

use eframe::egui::{Align2, FontId, Painter, Rect, pos2};
use logsy_parser::UtcTimestamp;

use super::chart_view::{Across, ChartContent, ChartGeometry, ValueAxis, ticks};
use crate::ui::number_text::grouped;
use crate::ui::{Palette, sizes};
use crate::{number_ticks, time_ticks, value_ticks};

pub(super) fn draw_axes(
    painter: &Painter,
    palette: &Palette,
    geometry: &ChartGeometry,
    area: Rect,
    (content, labels): (&ChartContent<'_>, &[(f64, String)]),
) {
    let plot = geometry.plot;
    let font = FontId::proportional(sizes::GRAPH_LABELS);
    let line = (sizes::THIN_LINE, palette.border);
    for (value, label) in labels {
        let y = geometry.y_of_value(*value);
        painter.hline(plot.x_range(), y, line);
        let at = pos2(plot.min.x - sizes::SPACE, y);
        painter.text(
            at,
            Align2::RIGHT_CENTER,
            label,
            font.clone(),
            palette.muted_text,
        );
    }
    painter.vline(
        plot.min.x,
        plot.y_range(),
        (sizes::THIN_LINE, palette.secondary_text),
    );
    let (labels, name) = match content.across {
        Across::Time(time_of) => (time_labels(geometry, time_of), "UTC"),
        Across::Bins { edge, unit } => (edge_labels(geometry, edge), unit.unwrap_or_default()),
        Across::Ranks => (rank_labels(geometry), "Rank"),
    };
    // Each label stays within the plot's width and clear of the one before.
    let mut free_from = plot.min.x;
    for (x, label) in labels {
        let galley = painter.layout_no_wrap(label, font.clone(), palette.secondary_text);
        let width = galley.size().x;
        let left = (x - width / 2.0).clamp(plot.min.x, (plot.max.x - width).max(plot.min.x));
        if left < free_from {
            continue;
        }
        free_from = left + width + 2.0 * sizes::SPACE;
        painter.vline(x, plot.max.y..=plot.max.y + sizes::SPACE, line);
        let at = pos2(left, plot.max.y + sizes::SPACE);
        painter.galley(at, galley, palette.secondary_text);
    }
    let at = pos2(area.min.x, plot.max.y + sizes::SPACE);
    painter.text(at, Align2::LEFT_TOP, name, font, palette.secondary_text);
}

/// Round times among the buckets in view, where each is and its label.
fn time_labels(
    geometry: &ChartGeometry,
    time_of: &dyn Fn(Range<usize>) -> Option<(UtcTimestamp, UtcTimestamp)>,
) -> Vec<(f32, String)> {
    let plot = geometry.plot;
    let Some((start, end)) = time_of(geometry.first..geometry.first + geometry.len) else {
        return Vec::new();
    };
    let room = plot.width() - sizes::CHART_TIME_LABEL / 2.0;
    let most = ticks(room, sizes::CHART_TIME_LABEL);
    let span = (end.distance(start).as_nanos() as f64).max(1.0);
    time_ticks(start, end, most)
        .into_iter()
        .map(|tick| {
            let share = tick.at.distance(start).as_nanos() as f64 / span;
            (plot.min.x + (share as f32) * plot.width(), tick.label)
        })
        .collect()
}

/// The edges of the bins in view, where each is and its label; at most as
/// many as fit, every so many bins.
fn edge_labels(
    geometry: &ChartGeometry,
    edge: &dyn Fn(usize) -> Option<f64>,
) -> Vec<(f32, String)> {
    let most = ticks(geometry.plot.width(), sizes::CHART_TIME_LABEL).max(1);
    let every = geometry.len.div_ceil(most).max(1);
    let step = match (edge(0), edge(1)) {
        (Some(first), Some(second)) => second - first,
        _ => 1.0,
    };
    (geometry.first..=geometry.first + geometry.len)
        .step_by(every)
        .filter_map(|index| Some((geometry.x_of(index), number_label(edge(index)?, step))))
        .collect()
}

/// The ranks in view, under the middle of their bucket; at most as many as
/// fit, every so many.
fn rank_labels(geometry: &ChartGeometry) -> Vec<(f32, String)> {
    let most = ticks(geometry.plot.width(), sizes::CHART_TIME_LABEL).max(1);
    let every = geometry.len.div_ceil(most).max(1);
    (geometry.first..geometry.first + geometry.len)
        .step_by(every)
        .map(|index| (geometry.x_within(index, 0.5), grouped(index as u64 + 1)))
        .collect()
}

/// The ticks of the vertical axis, at most `most`, with their labels: the
/// first is the bottom of the plot and the last its top.
pub(super) fn axis_labels(values: ValueAxis<'_>, most: usize) -> Vec<(f64, String)> {
    match values {
        ValueAxis::Counts(top) => value_ticks(top, most)
            .into_iter()
            .map(|value| (value as f64, grouped(value)))
            .collect(),
        ValueAxis::Numbers { span, unit } => {
            let (low, high) = span.unwrap_or((0.0, 1.0));
            let ticks = number_ticks(low, high, most);
            let step = match ticks.as_slice() {
                [first, second, ..] => second - first,
                _ => 1.0,
            };
            let last = ticks.len().saturating_sub(1);
            ticks
                .into_iter()
                .enumerate()
                .map(|(index, value)| {
                    let mut label = number_label(value, step);
                    if let Some(unit) = unit.filter(|_| index == last) {
                        label.push(' ');
                        label.push_str(unit);
                    }
                    (value, label)
                })
                .collect()
        }
    }
}

/// `value` as a tick `step` apart from the next is labelled: grouped digits
/// with as many decimals as the step needs, or in exponent form when huge.
fn number_label(value: f64, step: f64) -> String {
    // Adding 0 turns -0 into 0.
    let value = value + 0.0;
    let decimals = if step >= 1.0 {
        0
    } else {
        (-step.log10()).ceil().max(0.0) as usize
    };
    if value.abs() >= 1e15 {
        return format!("{value:e}");
    }
    if decimals > 0 {
        return format!("{value:.decimals$}");
    }
    let digits = grouped(value.abs().round() as u64);
    if value < 0.0 {
        format!("-{digits}")
    } else {
        digits
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn number_labels_have_the_decimals_of_their_step() {
        assert_eq!(number_label(1_500.0, 500.0), "1,500");
        assert_eq!(number_label(-20.0, 10.0), "-20");
        assert_eq!(number_label(0.25, 0.05), "0.25");
        assert_eq!(number_label(0.3, 0.1), "0.3");
        assert_eq!(number_label(-0.0, 0.1), "0.0");
        assert_eq!(number_label(2e18, 1e18), "2e18");
        // Steps as the ticks make them, a power of ten at a time: as many
        // decimals as the power, however the float rounds.
        for power in 1..=12 {
            for times in [1.0, 2.0, 5.0] {
                let step = times * 10f64.powi(-power);
                let label = number_label(step, step);
                let decimals = label.split_once('.').map_or(0, |(_, after)| after.len());
                assert_eq!(decimals, power as usize, "{step}: {label}");
            }
        }
    }
}
