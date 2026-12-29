//! What the Metrics tab says in words: how far reading is, what is not in
//! the series, how they are drawn, and the values of buckets. Every name
//! from a log or the form goes through `DisplayText`.

use std::ops::Range;

use logsy_analytics::{MetricCounts, MetricValue};

use crate::ui::chart::{period, safe, untimed_note, width};
use crate::ui::number_text::grouped;
use crate::{ActiveMetrics, ChartedSeries, Freshness, MetricLine, MetricsStage, Workbench};

/// "1 value", "2 values".
pub(super) fn values(count: u64) -> String {
    match count {
        1 => "1 value".to_owned(),
        count => format!("{} values", grouped(count)),
    }
}

/// A value as written: integers in full, floats as they are.
fn value(value: MetricValue) -> String {
    match value {
        MetricValue::Integer(value) if value < 0 => format!("-{}", grouped(value.unsigned_abs())),
        MetricValue::Integer(value) => grouped(value.unsigned_abs()),
        MetricValue::Float(value) => number(value),
    }
}

/// A computed number, with at most 6 significant digits.
pub(super) fn number(value: f64) -> String {
    let text = format!("{value:.6}");
    let text = text.trim_end_matches('0').trim_end_matches('.');
    if text == "-0" {
        "0".to_owned()
    } else {
        text.to_owned()
    }
}

/// The series' name and unit.
pub(super) fn series_name(series: &ChartedSeries) -> String {
    match series.unit() {
        Some(unit) => format!("{} ({})", safe(series.name()), unit.symbol()),
        None => safe(series.name()),
    }
}

/// How far reading is, in one sentence.
pub(super) fn stage_text(active: &ActiveMetrics, workbench: &Workbench) -> String {
    match active.stage() {
        MetricsStage::Waiting => {
            let has_metric = workbench
                .metrics_choice(active.tab())
                .is_some_and(|choice| !choice.series.is_empty());
            let sources = workbench.session().sources().iter();
            if !has_metric {
                "A metric is a number in each event, such as took=12ms. Name one below, then choose Chart.".to_owned()
            } else if sources.clone().any(|one| one.reading().profile.is_some()) {
                "Waiting for the sources to be opened.".to_owned()
            } else {
                "No source has a profile yet: choose how sources are read.".to_owned()
            }
        }
        MetricsStage::Reading => {
            let progress = active.progress();
            match progress.total.filter(|total| *total > 0) {
                Some(total) => {
                    let percent = progress.completed.saturating_mul(100) / total;
                    format!("Reading the metrics… {percent}% read.")
                }
                None => "Reading the metrics…".to_owned(),
            }
        }
        MetricsStage::Read if active.has_no_times() => {
            "No event has a time that can be placed, so there is nothing to draw.".to_owned()
        }
        MetricsStage::Read => read(active),
        MetricsStage::Cancelled => "Reading was cancelled.".to_owned(),
        MetricsStage::Invalid(problem) => format!(
            "Metric {} cannot be used; the error is under its inputs.",
            problem.series + 1
        ),
        MetricsStage::Failed(why) => {
            format!("The metrics could not be read: {}.", safe(why))
        }
    }
}

/// What all the series hold, in one sentence.
pub(super) fn read(active: &ActiveMetrics) -> String {
    let all: u64 = active
        .series()
        .iter()
        .map(|series| series.summary().total_count())
        .sum();
    let bucket = active
        .time_range(0..1)
        .map(|range| width(range.start(), range.end()))
        .unwrap_or_default();
    format!(
        "{} in {} buckets of {}.",
        values(all),
        grouped(active.bucket_count() as u64),
        bucket
    )
}

/// How the series are drawn: which values the lines go through, the error
/// bound of a percentile, and whether values were left out of the drawing.
pub(super) fn drawn(active: &ActiveMetrics) -> Vec<String> {
    let line = active.line();
    let bucket = active
        .time_range(0..1)
        .map(|range| width(range.start(), range.end()))
        .unwrap_or_default();
    let mut lines = Vec::new();
    match line {
        MetricLine::Values => {
            for series in active.series().iter().filter(|one| one.is_downsampled()) {
                lines.push(format!(
                    "{}: downsampled, {} drawn as {} points, the smallest and largest of \
                     each {bucket} bucket.",
                    series_name(series),
                    values(series.summary().total_count()),
                    grouped(series.points().points().len() as u64)
                ));
            }
        }
        MetricLine::Mean => lines.push(format!(
            "Aggregated: each point is the exact mean of a {bucket} bucket."
        )),
        _ => {
            let label = (0..active.series().len())
                .flat_map(|series| (0..active.bucket_count()).map(move |bucket| (series, bucket)))
                .find_map(|(series, bucket)| active.percentile(series, bucket, line));
            let mut text = format!(
                "Aggregated: each point is the {} of a {bucket} bucket",
                line.name()
            );
            if let Some((_, label)) = label {
                text.push_str(&format!(", a {label}"));
            }
            text.push('.');
            lines.push(text);
            let collapsed = (0..active.series().len()).any(|series| {
                (0..active.bucket_count()).any(|bucket| {
                    active
                        .percentile(series, bucket, line)
                        .is_some_and(|(_, label)| label.lowest_collapsed)
                })
            });
            if collapsed {
                lines.push(
                    "In some buckets the lowest values exceeded the sketch's range; their \
                     numbers below say so."
                        .to_owned(),
                );
            }
        }
    }
    if active.common_unit().is_none() {
        lines.push("The metrics have different units, which share one axis.".to_owned());
    }
    lines
}

/// What the user must know about the series: what is outside them, which
/// sources are not in them, and which changed since.
pub(super) fn notes(active: &ActiveMetrics) -> Vec<String> {
    let mut lines = Vec::new();
    for series in active.series() {
        let name = series_name(series);
        let outside = series.summary().outside_range();
        if outside > 0 {
            lines.push(format!("{name}: {} outside the range.", values(outside)));
        }
        let left = left_out(series.counts());
        if !left.is_empty() {
            lines.push(format!("{name}: {left}."));
        }
        for skipped in series.not_applied() {
            lines.push(format!(
                "{name} is not read from {}: {}.",
                safe(&skipped.label),
                safe(&skipped.reason)
            ));
        }
    }
    lines.extend(active.untimed().and_then(untimed_note));
    for left in active.left_out() {
        lines.push(format!(
            "{} is not read: {}.",
            safe(&left.label),
            safe(&left.reason.to_string())
        ));
    }
    for failed in active.failed() {
        lines.push(format!(
            "{} could not be read and is in no series: {}.",
            safe(&failed.label),
            safe(&failed.reason)
        ));
    }
    for (source, label) in active.read_sources() {
        let label = safe(label);
        match active.freshness(source) {
            Freshness::Unchanged => {}
            Freshness::Grown => {
                lines.push(format!(
                    "{label} has grown since; chart again to include it."
                ));
            }
            Freshness::Replaced => lines.push(format!(
                "{label} was replaced since; the series are of the old file."
            )),
            Freshness::Closed => lines.push(format!("{label} was closed since.")),
        }
    }
    lines
}

/// The records that gave no value, in words; empty if there are none.
fn left_out(counts: MetricCounts) -> String {
    let untimed = counts
        .missing_timestamps
        .saturating_add(counts.invalid_timestamps)
        .saturating_add(counts.unplaced_timestamps);
    let mut parts = Vec::new();
    if counts.missing_values > 0 {
        parts.push(format!(
            "{} records without a value",
            grouped(counts.missing_values)
        ));
    }
    if counts.invalid_values > 0 {
        parts.push(format!(
            "{} with a value that is not a number",
            grouped(counts.invalid_values)
        ));
    }
    if untimed > 0 {
        parts.push(format!(
            "{} with no time that can be placed",
            grouped(untimed)
        ));
    }
    if counts.truncated > 0 {
        parts.push(format!("{} read only in part", grouped(counts.truncated)));
    }
    parts.join(", ")
}

/// The values of `buckets`, a line for the time and one per series.
pub(super) fn numbers(active: &ActiveMetrics, buckets: Range<usize>) -> Vec<String> {
    let total = active.bucket_count();
    let Some(range) = active.time_range(buckets.clone()) else {
        return Vec::new();
    };
    let which = if buckets.len() == 1 {
        format!("Bucket {} of {}", buckets.start + 1, grouped(total as u64))
    } else {
        format!(
            "Buckets {} to {} of {}",
            buckets.start + 1,
            buckets.end,
            grouped(total as u64)
        )
    };
    let mut lines = vec![format!("{which}: {}", period(range.start(), range.end()))];
    for (index, series) in active.series().iter().enumerate() {
        lines.push(series_numbers(active, index, series, buckets.clone()));
    }
    lines
}

fn series_numbers(
    active: &ActiveMetrics,
    index: usize,
    series: &ChartedSeries,
    buckets: Range<usize>,
) -> String {
    let name = series_name(series);
    let summaries = series.summary().buckets().get(buckets.clone());
    let summaries = summaries.unwrap_or_default();
    let count: u64 = summaries.iter().map(|one| one.stats().count()).sum();
    if count == 0 {
        return format!("{name}: no value");
    }
    let min = summaries
        .iter()
        .filter_map(|one| one.stats().min())
        .map(|one| one.value);
    let max = summaries
        .iter()
        .filter_map(|one| one.stats().max())
        .map(|one| one.value);
    let compare = |a: &MetricValue, b: &MetricValue| {
        crate::metrics::as_float(*a).total_cmp(&crate::metrics::as_float(*b))
    };
    let mut text = format!("{name}: {}", values(count));
    if let (Some(min), Some(max)) = (min.min_by(compare), max.max_by(compare)) {
        text.push_str(&format!(
            ", smallest {}, largest {}",
            value(min),
            value(max)
        ));
    }
    if buckets.len() != 1 {
        text.push_str("; the mean and percentiles are given per bucket");
        return text;
    }
    if let Some(mean) = active.line_value(index, buckets.start, MetricLine::Mean) {
        text.push_str(&format!(", mean {}", number(mean)));
    }
    let line = active.line();
    if let Some((estimate, label)) = active.percentile(index, buckets.start, line) {
        text.push_str(&format!(
            ", {} about {} ({label})",
            line.name(),
            number(estimate)
        ));
    }
    text
}

/// What the bucket under the pointer holds, in one line.
pub(super) fn under_pointer(active: &ActiveMetrics, bucket: usize) -> Option<String> {
    let range = active.time_range(bucket..bucket + 1)?;
    let parts: Vec<_> = active
        .series()
        .iter()
        .map(|series| {
            let summary = series.summary().buckets().get(bucket);
            let count = summary.map_or(0, |one| one.stats().count());
            format!("{} {}", series_name(series), values(count))
        })
        .collect();
    Some(format!(
        "Under the pointer: {}: {}",
        period(range.start(), range.end()),
        parts.join(", ")
    ))
}
