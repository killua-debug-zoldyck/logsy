//! What the top occurrences of a field say in words: the exact
//! totals, what is not shown and why, the sources without the field, and
//! the values of some ranks. Every value and name goes through
//! `DisplayText`.

use std::ops::Range;

use logsy_analytics::DistributionLimits;
use logsy_model::SourceId;

use super::frequency_text::{events, safe};
use crate::TopOccurrences;
use crate::ui::number_text::grouped;

/// What to do to see top values.
pub(super) const ASK: &str =
    "Type a field of the profiles in Top values of field above, then press Enter.";

/// That the time range does not apply.
pub(super) const WHATEVER_TIME: &str =
    "Top values count every event of the counted files, whatever its time.";

/// The events with a value, how many differ, and those without one:
/// "message: 8 events with a value, 3 different; 0 without the field, 0 not
/// valid."
pub(super) fn totals(top: &TopOccurrences) -> String {
    let values = top.values();
    format!(
        "{}: {} with a value, {} different; {} without the field, {} not valid.",
        safe(top.field()),
        events(values.with_value()),
        grouped(values.distinct() as u64),
        grouped(values.missing()),
        grouped(values.invalid()),
    )
}

/// How many are shown, and every event with a value that is not, by why.
pub(super) fn not_shown(top: &TopOccurrences) -> String {
    let values = top.values();
    let limits = DistributionLimits::default();
    let shown = match values.entries().len() {
        1 => "the most frequent".to_owned(),
        count => format!("the {} most frequent", grouped(count as u64)),
    };
    format!(
        "Shown: {shown}. Not shown: {} with other values, {} past the limit of {} different \
         values, {} longer than {} bytes.",
        events(values.not_shown()),
        grouped(values.untracked()),
        grouped(limits.max_distinct_values() as u64),
        grouped(values.too_long()),
        grouped(limits.max_value_len() as u64),
    )
}

/// A line per source whose profile has no such field.
pub(super) fn not_defined(top: &TopOccurrences) -> Vec<String> {
    top.not_defined()
        .iter()
        .map(|(_, label)| format!("{} has no field {}.", safe(label), safe(top.field())))
        .collect()
}

/// What `ranks` hold: "Rank 1 of 3: c: 4 events, first in c.log, line 3",
/// or "Ranks 1 to 2 of 3: 6 events; c: 4, b: 2". `label_of` names a
/// source.
pub(super) fn ranks_text(
    top: &TopOccurrences,
    ranks: Range<usize>,
    label_of: &dyn Fn(SourceId) -> String,
) -> String {
    let entries = top.values().entries();
    let total = grouped(entries.len() as u64);
    let chosen = entries.get(ranks.clone()).unwrap_or_default();
    if let [one] = chosen {
        let first = one.first;
        return format!(
            "Rank {} of {total}: {}: {}, first in {}, line {}",
            ranks.start + 1,
            safe(&one.value),
            events(one.count),
            safe(&label_of(first.provenance().source())),
            grouped(first.lines().first()),
        );
    }
    let sum = chosen
        .iter()
        .fold(0, |sum: u64, one| sum.saturating_add(one.count));
    let each: Vec<_> = chosen
        .iter()
        .map(|one| format!("{}: {}", safe(&one.value), grouped(one.count)))
        .collect();
    format!(
        "Ranks {} to {} of {total}: {}; {}",
        ranks.start + 1,
        ranks.end,
        events(sum),
        each.join(", ")
    )
}

/// Why there are no top values of `field`.
pub(super) fn not_counted(field: &str, why: &str) -> String {
    format!(
        "The top values of {} could not be counted: {why}.",
        safe(field)
    )
}
