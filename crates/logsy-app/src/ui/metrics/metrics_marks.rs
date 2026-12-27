//! The marks of the Metrics chart: each series a line in its colour and
//! pattern, with its marker, broken wherever a bucket has no value, and a
//! legend that names each series with its unit.

use eframe::egui::{Painter, Pos2, pos2};

use super::metrics_text::series_name;
use crate::metrics::as_float;
use crate::ui::chart::{
    ChartGeometry, LegendEntry, LegendSample, draw_marker, draw_series_line, series_color,
};
use crate::ui::{Palette, sizes};
use crate::{ActiveMetrics, MetricLine};

/// Points of one run of a line: values in the same or neighbouring buckets.
type Run = Vec<Pos2>;

pub(super) fn draw_marks(
    painter: &Painter,
    palette: &Palette,
    geometry: &ChartGeometry,
    active: &ActiveMetrics,
) {
    // One bucket either side, so that a line runs on to the plot's edge.
    let first = geometry.first.saturating_sub(1);
    let last = geometry.first + geometry.len;
    let every_marker = geometry.bucket_width() >= 3.0 * sizes::CHART_MARKER;
    for index in 0..active.series().len() {
        let color = series_color(palette, index);
        for run in runs(active, geometry, index, first..=last) {
            draw_series_line(painter, &run, index, color);
            // A value alone has only its marker to be seen by.
            if every_marker || run.len() == 1 {
                for at in &run {
                    draw_marker(painter, *at, index, color);
                }
            }
        }
    }
}

/// The runs of series `index` in `buckets`: a run ends where a bucket has no
/// value, so that a gap is never joined across or drawn as zero.
fn runs(
    active: &ActiveMetrics,
    geometry: &ChartGeometry,
    index: usize,
    buckets: std::ops::RangeInclusive<usize>,
) -> Vec<Run> {
    let mut placed: Vec<(usize, Pos2)> = Vec::new();
    let line = active.line();
    if line == MetricLine::Values {
        let Some(series) = active.series().get(index) else {
            return Vec::new();
        };
        for point in series.points().points() {
            let Some((bucket, share)) = active.place(point.timestamp.instant()) else {
                continue;
            };
            if buckets.contains(&bucket) {
                let x = geometry.x_within(bucket, share);
                placed.push((bucket, pos2(x, geometry.y_of_value(as_float(point.value)))));
            }
        }
    } else {
        for bucket in buckets {
            if let Some(value) = active.line_value(index, bucket, line) {
                let x = geometry.x_within(bucket, 0.5);
                placed.push((bucket, pos2(x, geometry.y_of_value(value))));
            }
        }
    }
    split_runs(placed)
}

/// `placed` points, each with its bucket and in time order, in runs: a run
/// goes on in the same or the next bucket, and ends before a bucket without
/// a point.
fn split_runs(placed: Vec<(usize, Pos2)>) -> Vec<Run> {
    let mut runs: Vec<Run> = Vec::new();
    let mut before = None;
    for (bucket, at) in placed {
        match (before, runs.last_mut()) {
            (Some(previous), Some(run)) if bucket <= previous + 1 => run.push(at),
            _ => runs.push(vec![at]),
        }
        before = Some(bucket);
    }
    runs
}

/// The legend: each series with its sample and its name and unit.
pub(super) fn legend(active: &ActiveMetrics) -> Vec<LegendEntry> {
    active
        .series()
        .iter()
        .enumerate()
        .map(|(index, series)| LegendEntry {
            sample: LegendSample::Series(index),
            name: series_name(series),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bucket_without_a_value_breaks_the_line() {
        let at = |x: f32| pos2(x, 0.0);
        let placed = vec![
            (0, at(0.0)),
            (1, at(1.0)),
            (3, at(3.0)),
            (3, at(3.5)),
            (5, at(5.0)),
        ];
        let runs = split_runs(placed);
        assert_eq!(
            runs,
            [
                vec![at(0.0), at(1.0)],
                vec![at(3.0), at(3.5)],
                vec![at(5.0)]
            ]
        );
        assert!(split_runs(Vec::new()).is_empty());
    }
}
