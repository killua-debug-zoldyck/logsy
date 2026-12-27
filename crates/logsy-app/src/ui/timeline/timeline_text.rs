//! What the bar of the timeline says.

use logsy_parser::Timeline;

use crate::ui::number_text::grouped;
use crate::{ActiveTimeline, DisplayText, Freshness, Progress, TimelineStage, Workbench};

/// Most characters of a line of the bar; a reason can quote a file.
const COLUMNS: usize = 1_000;

/// How far the timeline is, in one line.
pub(super) fn state_text(active: &ActiveTimeline, workbench: &Workbench) -> String {
    match active.stage() {
        TimelineStage::Waiting => waiting(workbench).to_owned(),
        TimelineStage::Building => {
            format!("Reading the sources, {}%", percent(active.progress()))
        }
        TimelineStage::Built => active.timeline().map_or_else(String::new, entries),
        TimelineStage::Cancelled => "Building was cancelled.".to_owned(),
        TimelineStage::Failed(why) => {
            // A reason of several lines is one line here.
            let why = why.split_whitespace().collect::<Vec<_>>().join(" ");
            safe(&format!("The timeline could not be built: {why}"))
        }
    }
}

fn waiting(workbench: &Workbench) -> &'static str {
    let sources = workbench.session().sources();
    if sources.is_empty() {
        "No file is open. Open logs, then choose how each is read."
    } else if sources.iter().all(|one| one.reading().profile.is_none()) {
        "No source has a profile yet. Choose how each source is read."
    } else {
        "Waiting for the files to open."
    }
}

fn percent(progress: Progress) -> u64 {
    let total = progress.total.unwrap_or(0).max(1);
    // In 128 bits, because a hundred times the bytes may not fit into 64.
    let percent = u128::from(progress.completed) * 100 / u128::from(total);
    percent.min(100) as u64
}

fn entries(timeline: &Timeline) -> String {
    let shown = timeline.len() as u64;
    let events = timeline.counts().events;
    let noun = if shown == 1 { "entry" } else { "entries" };
    let mut text = format!("{} {noun}", grouped(shown));
    if events > shown {
        text.push_str(&format!(" of {} events", grouped(events)));
    }
    text
}

/// What the user has to know about the built timeline, each in a line.
pub(super) fn notes(active: &ActiveTimeline, workbench: &Workbench) -> Vec<String> {
    let mut notes = changed(active);
    if let Some(timeline) = active.timeline() {
        if let Some(cap) = timeline.notice() {
            let cap = cap.to_string().replacen('s', "S", 1);
            notes.push(format!("{cap}."));
        }
        if timeline.is_empty() {
            notes.push("No event to show.".to_owned());
        }
        notes.extend(hidden(timeline, active, workbench));
        notes.extend(untimed(timeline));
        let out_of_order = timeline.counts().out_of_order;
        if out_of_order > 0 {
            notes.push(format!(
                "{} out of the order of {}.",
                counted(out_of_order, "event stands", "events stand"),
                if out_of_order == 1 {
                    "its file"
                } else {
                    "their file"
                }
            ));
        }
        for report in timeline.reports() {
            if let Err(error) = &report.result {
                let label = active.read_sources().iter();
                let label = label.filter(|one| one.source == report.source);
                let label: String = label.map(|one| one.label.clone()).collect();
                notes.push(format!(
                    "{label} could not be read to its end: {error}. What was read before is \
                     in the timeline."
                ));
            }
        }
    }
    notes.iter().map(|note| safe(note)).collect()
}

/// The sources that are not as they were when they were read.
fn changed(active: &ActiveTimeline) -> Vec<String> {
    let read = active.read_sources().iter();
    let changed = read.filter_map(|one| {
        let label = &one.label;
        match active.freshness(one.source) {
            Freshness::Unchanged => None,
            Freshness::Grown => Some(format!(
                "{label} has grown since the timeline was built. Build it again to see the new \
                 lines."
            )),
            Freshness::Replaced => Some(format!(
                "{label} was rotated, truncated or replaced since: its rows are from the old \
                 file and lead nowhere. Build the timeline again."
            )),
            Freshness::Closed => Some(format!("{label} was closed since.")),
        }
    });
    changed.collect()
}

/// How much each filter that is on hides.
fn hidden(timeline: &Timeline, active: &ActiveTimeline, workbench: &Workbench) -> Option<String> {
    let session = workbench.session();
    let filter = match session.tab(active.tab())?.content() {
        crate::TabContent::Timeline(filter) => filter,
        crate::TabContent::Source(_) | crate::TabContent::Metrics(_) => return None,
    };
    let hidden = timeline.counts().hidden;
    let filters = [
        ("source", filter.sources.is_some(), hidden.source),
        ("time", filter.time.is_some(), hidden.time),
        ("severity", filter.severity.is_some(), hidden.severity),
        ("text", filter.text.is_some(), hidden.text),
    ];
    let parts: Vec<String> = filters
        .into_iter()
        .filter(|(_, is_on, count)| *is_on || *count > 0)
        .map(|(name, _, count)| format!("by the {name} filter: {}", grouped(count)))
        .collect();
    let mut text = (!parts.is_empty()).then(|| format!("Hidden {}.", parts.join(", ")))?;
    let truncated = timeline.counts().truncated;
    if filter.text.is_some() && truncated > 0 {
        text.push_str(&format!(
            " Only the start of {} was searched.",
            counted(truncated, "long event", "long events")
        ));
    }
    Some(text)
}

fn untimed(timeline: &Timeline) -> Option<String> {
    let untimed = timeline.counts().untimed;
    let all = untimed.missing + untimed.invalid + untimed.unplaced;
    if all == 0 {
        return None;
    }
    let reasons = [
        (untimed.missing, "without a timestamp"),
        (untimed.invalid, "with a timestamp that cannot be read"),
        (untimed.unplaced, "that need a time zone or a year"),
    ];
    let reasons: Vec<String> = reasons
        .into_iter()
        .filter(|(count, _)| *count > 0)
        .map(|(count, why)| format!("{} {why}", grouped(count)))
        .collect();
    Some(format!(
        "{} without a usable time: {}.",
        counted(all, "event", "events"),
        reasons.join(", ")
    ))
}

fn counted(count: u64, one: &str, more: &str) -> String {
    let noun = if count == 1 { one } else { more };
    format!("{} {noun}", grouped(count))
}

/// Labels and reasons can quote files.
pub(super) fn safe(text: &str) -> String {
    DisplayText::new(text, 0, COLUMNS).text().to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn progress_is_a_share_of_the_total_and_never_more_than_it() {
        for (completed, total, expected) in [
            (0, None, 0),
            (5, Some(10), 50),
            (u64::MAX - 1, Some(u64::MAX), 99),
            (20, Some(10), 100),
        ] {
            assert_eq!(percent(Progress { completed, total }), expected);
        }
    }
}
