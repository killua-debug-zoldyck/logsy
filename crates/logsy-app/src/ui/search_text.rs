use logsy_search::SearchSummary;

use super::number_text::{grouped, size};
use crate::{ActiveSearch, OpenView, SearchStage, StepNotice};

/// What is said of a search: how far it is, and what the user has to know
/// about its results.
pub(super) struct SearchText {
    /// In one line.
    pub(super) state: String,
    /// Each in a line of its own.
    pub(super) notes: Vec<String>,
}

/// The texts for `search`. `view` is the searched file, if it is shown and
/// still the same.
pub(super) fn search_text(search: &ActiveSearch, view: Option<&OpenView<'_>>) -> SearchText {
    let totals = search.totals();
    let percent = percent(totals.searched_bytes, totals.total_bytes);
    let matches = match totals.found {
        0 => "No match".to_owned(),
        1 => "1 match".to_owned(),
        more => format!("{} matches", grouped(more)),
    };
    let state = match search.stage() {
        SearchStage::Running => format!("Searching, {percent}%: {matches} so far"),
        SearchStage::Stopped => format!("Stopped at {percent}%: {matches}"),
        SearchStage::Failed(_) if totals.found == 0 => "Nothing was found".to_owned(),
        SearchStage::Failed(_) => format!("Ended at {percent}%: {matches}"),
        SearchStage::Complete(_) => match search.current_index() {
            Some(index) if totals.found > 1 => {
                format!("Match {} of {}", grouped(index + 1), grouped(totals.found))
            }
            _ => matches,
        },
    };
    let mut notes = Vec::new();
    if let SearchStage::Failed(reason) = search.stage() {
        notes.push(format!("The search failed: {reason}"));
    }
    if search.is_stale() {
        notes.push(
            "The file was rotated, replaced or truncated since. These results are from the old \
             one, and nothing goes to them. Search again for the new one."
                .to_owned(),
        );
    } else {
        notes.extend(search.notice().and_then(step_text).map(str::to_owned));
    }
    if let Some(view) = view
        && view.hides_current_match()
        && let Some(current) = search.current()
    {
        notes.push(format!(
            "This match is in a part of its line that is not shown, at byte offset {}.",
            grouped(current.matched.start().get())
        ));
    }
    if let Some(cap) = totals.notice {
        let shown = cap.to_string().replacen('s', "S", 1);
        notes.push(format!("{shown}."));
    }
    if let SearchStage::Complete(summary) = search.stage() {
        notes.extend(cut_lines(summary));
        let len = view.map_or(0, |view| view.now.source_len);
        if len > totals.total_bytes {
            notes.push(format!(
                "Searched up to {}. {} more were written since.",
                size(totals.total_bytes),
                size(len - totals.total_bytes)
            ));
        }
    }
    SearchText { state, notes }
}

fn cut_lines(summary: &SearchSummary) -> Option<String> {
    let lines = match summary.truncated_lines {
        0 => return None,
        1 => "1 line is".to_owned(),
        more => format!("{} lines are", grouped(more)),
    };
    Some(format!(
        "{lines} too long to search: only the start was searched."
    ))
}

/// What to say about a step, unless the number of matches says it.
fn step_text(notice: StepNotice) -> Option<&'static str> {
    Some(match notice {
        StepNotice::WentOnFromStart => "No further match: this is the first one.",
        StepNotice::WentOnFromEnd => "No earlier match: this is the last one.",
        StepNotice::NoneFurtherYet => "No further match yet. The search still runs.",
        StepNotice::NoneFurtherKnown => {
            "No further match is known: not every match of the file is in the list."
        }
        StepNotice::NoneEarlier => "There is no earlier match.",
        StepNotice::NoMatch | StepNotice::Stale => return None,
    })
}

fn percent(part: u64, whole: u64) -> u64 {
    if part >= whole {
        return 100;
    }
    // In 128 bits, because a hundred times the bytes may not fit into 64. The
    // result is below 100, so it fits again.
    (u128::from(part) * 100 / u128::from(whole)) as u64
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_search_is_at_a_hundred_percent_only_at_the_end() {
        for (part, whole, expected) in [
            (0, 0, 100),
            (0, 5, 0),
            (4, 5, 80),
            (u64::MAX - 1, u64::MAX, 99),
            (7, 5, 100),
        ] {
            assert_eq!(percent(part, whole), expected, "{part} of {whole}");
        }
    }
}
