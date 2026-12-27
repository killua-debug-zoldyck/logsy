//! What the Events chart says in words: how far the count is, where in time
//! it is, what is not in it, and the numbers of buckets. Every name from a log goes through
//! `DisplayText`.

use std::ops::Range;

use logsy_parser::Severity;

pub(super) use crate::ui::chart::{events, safe};
use crate::ui::chart::{period, untimed_note, width};
use crate::ui::number_text::grouped;
use crate::{ActiveFrequency, FrequencyChoice, FrequencyStage, Freshness, Workbench};

/// How far the count is, in one sentence.
pub(super) fn stage_text(active: &ActiveFrequency, workbench: &Workbench) -> String {
    match active.stage() {
        FrequencyStage::Waiting => {
            let sources = workbench.session().sources().iter();
            if sources.clone().any(|one| one.reading().profile.is_some()) {
                "Waiting for the sources to be opened.".to_owned()
            } else {
                "No source has a profile yet: choose how sources are read.".to_owned()
            }
        }
        FrequencyStage::Counting => {
            let progress = active.progress();
            match progress.total.filter(|total| *total > 0) {
                Some(total) => {
                    let percent = progress.completed.saturating_mul(100) / total;
                    format!("Counting… {percent}% read.")
                }
                None => "Counting…".to_owned(),
            }
        }
        FrequencyStage::Counted if active.has_no_times() => {
            "No event has a time that can be placed, so there is nothing to draw.".to_owned()
        }
        FrequencyStage::Counted => counted(active),
        FrequencyStage::Cancelled => "Counting was cancelled.".to_owned(),
        FrequencyStage::Failed(why) => {
            format!("The events could not be counted: {}.", safe(why))
        }
    }
}

/// Where in time the count is: the whole time, or the range counted in it.
pub(super) fn breadcrumb(choice: &FrequencyChoice) -> String {
    match choice.range {
        None => "Whole time.".to_owned(),
        Some(range) => format!("Whole time › {}.", period(range.start(), range.end())),
    }
}

/// What the whole count holds, in one or two sentences.
pub(super) fn counted(active: &ActiveFrequency) -> String {
    let total = active.window().total();
    let all = active.values(0..total);
    let width = active
        .time_range(0..1)
        .map(|range| width(range.start(), range.end()));
    let mut text = format!(
        "{} in {} buckets of {}.",
        events(all.as_ref().map_or(0, |values| values.total)),
        grouped(total as u64),
        width.unwrap_or_default()
    );
    if let Some(matched) = all.and_then(|values| values.query) {
        text.push_str(&format!(" {} of them match the query.", grouped(matched)));
    }
    text
}

/// How the chart draws the counts, for its picture: every bar is exact.
pub(super) fn drawn(active: &ActiveFrequency) -> String {
    let bucket = active
        .time_range(0..1)
        .map(|range| width(range.start(), range.end()))
        .unwrap_or_default();
    let query = if active.has_query() {
        ", and the line counts the events that match the query"
    } else {
        ""
    };
    format!(
        "Aggregated: each bar is the exact number of events in a {bucket} bucket, by severity{query}; nothing is downsampled."
    )
}

/// What the user must know about the counts: what is outside them, which
/// events have no time and why, which sources are not in them, and which
/// changed since.
pub(super) fn notes(active: &ActiveFrequency) -> Vec<String> {
    let mut lines = Vec::new();
    if let Some(frequency) = active.frequency() {
        let outside = frequency.outside_range();
        if outside > 0 {
            let verb = if outside == 1 { "is" } else { "are" };
            lines.push(format!("{} {verb} outside the range.", events(outside)));
        }
    }
    lines.extend(active.untimed().and_then(untimed_note));
    for left in active.left_out() {
        lines.push(format!(
            "{} is not counted: {}.",
            safe(&left.label),
            safe(&left.reason.to_string())
        ));
    }
    for failed in active.failed() {
        lines.push(format!(
            "{} could not be read and is not counted: {}.",
            safe(&failed.label),
            safe(&failed.reason)
        ));
    }
    for (source, label) in active.counted_sources() {
        let label = safe(label);
        match active.freshness(source) {
            Freshness::Unchanged => {}
            Freshness::Grown => {
                lines.push(format!(
                    "{label} has grown since; count again to include it."
                ));
            }
            Freshness::Replaced => lines.push(format!(
                "{label} was replaced since; the counts are of the old file."
            )),
            Freshness::Closed => lines.push(format!("{label} was closed since.")),
        }
    }
    lines
}

/// The numbers of `buckets` of `total`, a line each: which and when, the
/// events by level, and the query's matches if there is a query.
pub(super) fn numbers(
    active: &ActiveFrequency,
    buckets: Range<usize>,
    query: Option<&str>,
) -> Vec<String> {
    let total = active.window().total();
    let Some(values) = active.values(buckets.clone()) else {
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
    let level = |level| grouped(values.level(level));
    let mut lines = vec![
        format!("{which}: {}", period(values.start, values.end)),
        format!(
            "{}: Critical {}, Error {}, Warning {}, Information {}, Debug {}, Trace {}, no level {}",
            events(values.total),
            level(Severity::Critical),
            level(Severity::Error),
            level(Severity::Warning),
            level(Severity::Info),
            level(Severity::Debug),
            level(Severity::Trace),
            grouped(values.no_level)
        ),
    ];
    if let (Some(matched), Some(query)) = (values.query, query) {
        lines.push(format!("Query \"{}\": {}", safe(query), events(matched)));
    }
    lines
}

/// What the bucket under the pointer holds, in one line.
pub(super) fn under_pointer(active: &ActiveFrequency, bucket: usize) -> Option<String> {
    let values = active.values(bucket..bucket + 1)?;
    Some(format!(
        "Under the pointer: {}: {}",
        period(values.start, values.end),
        events(values.total)
    ))
}
