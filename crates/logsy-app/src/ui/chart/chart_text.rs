//! What the charts say in words in the same way: names from a log made
//! safe, the width of a bucket, the time of some buckets, and why events
//! have no place on the timeline.

use logsy_parser::{UntimedCounts, UtcTimestamp};

use crate::ui::number_text::grouped;
use crate::{DisplayText, ReadingChoiceError};

/// Most characters of a name or a query that are shown.
const NAME: usize = 200;

pub(in crate::ui) fn safe(text: &str) -> String {
    DisplayText::new(text, 0, NAME).text().to_owned()
}

/// "1 event", "2 events".
pub(in crate::ui) fn events(count: u64) -> String {
    match count {
        1 => "1 event".to_owned(),
        count => format!("{} events", grouped(count)),
    }
}

/// Why events have no place on the timeline, in one sentence; `None` if
/// every event has one.
pub(in crate::ui) fn untimed_note(untimed: UntimedCounts) -> Option<String> {
    let all = untimed
        .missing
        .saturating_add(untimed.invalid)
        .saturating_add(untimed.unplaced);
    let verb = match all {
        0 => return None,
        1 => "has",
        _ => "have",
    };
    Some(format!(
        "{} {verb} no time that can be placed: {} without one, {} malformed, {} without a \
         zone or year.",
        events(all),
        grouped(untimed.missing),
        grouped(untimed.invalid),
        grouped(untimed.unplaced)
    ))
}

/// What the choice of the source called `label` lacks for its times to be
/// placed, and what to enter, as "How sources are read" says it.
pub(in crate::ui) fn lacking_note(label: &str, lacks: ReadingChoiceError) -> String {
    format!("{}: {lacks}.", safe(label))
}

/// The width of a bucket in words: 200 ms, 5 s, 15 min, 2 h, 7 days.
pub(in crate::ui) fn width(start: UtcTimestamp, end: UtcTimestamp) -> String {
    let millis = end.distance(start).as_millis();
    let (count, unit) = match millis {
        millis if millis < 1_000 => (millis, "ms"),
        millis if millis < 60_000 => (millis / 1_000, "s"),
        millis if millis < 3_600_000 => (millis / 60_000, "min"),
        millis if millis < 86_400_000 => (millis / 3_600_000, "h"),
        86_400_000 => return "1 day".to_owned(),
        millis => (millis / 86_400_000, "days"),
    };
    format!("{count} {unit}")
}

/// What a whole chart and the buckets in view hold, for screen readers:
/// `whole`, then the lines of `in_view`.
pub(in crate::ui) fn summary(whole: &str, in_view: &[String]) -> String {
    format!("{whole} In view: {}.", in_view.join(". "))
}

/// An instant as written on screen: `YYYY-MM-DD HH:MM:SS[.fff]`, in UTC.
fn written(at: UtcTimestamp) -> String {
    at.to_string().replace('T', " ").replace('Z', "")
}

/// The time from `start` to `end`: "2026-03-01 09:00:00 to 09:00:05 UTC",
/// with the date of the end only if it is another day.
pub(in crate::ui) fn period(start: UtcTimestamp, end: UtcTimestamp) -> String {
    let (start, end) = (written(start), written(end));
    let end = match (start.split_once(' '), end.split_once(' ')) {
        (Some((day, _)), Some((other, time))) if day == other => time.to_owned(),
        _ => end,
    };
    format!("{start} to {end} UTC")
}
