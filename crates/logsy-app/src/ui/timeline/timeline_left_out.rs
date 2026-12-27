//! What is said about the sources that are not in the timeline: a line each,
//! or one line for many with the same reason.

use super::timeline_text::safe;
use crate::{LeftOutReason, LeftOutSource, ReadingProblem};

/// Most sources with the same kind of reason that are each said at once.
const EACH: usize = 3;

/// The sources left out for one kind of reason.
pub(super) struct LeftOutGroup {
    /// The kind of reason, which tells a group from the others.
    pub(super) kind: &'static str,
    /// Says how many there are, if they are too many to say each.
    pub(super) summary: Option<String>,
    pub(super) lines: Vec<String>,
}

pub(super) fn left_out_groups(left_out: &[LeftOutSource]) -> Vec<LeftOutGroup> {
    let mut kinds: Vec<(&str, Vec<String>)> = Vec::new();
    for left in left_out {
        let kind = kind(&left.reason);
        let line = safe(&format!(
            "{} is not in the timeline: {}.",
            left.label, left.reason
        ));
        match kinds.iter_mut().find(|(one, _)| *one == kind) {
            Some((_, lines)) => lines.push(line),
            None => kinds.push((kind, vec![line])),
        }
    }
    kinds
        .into_iter()
        .map(|(kind, lines)| LeftOutGroup {
            kind,
            summary: (lines.len() > EACH)
                .then(|| format!("{} sources are not read: {kind}.", lines.len())),
            lines,
        })
        .collect()
}

fn kind(reason: &LeftOutReason) -> &'static str {
    match reason {
        LeftOutReason::Reading(ReadingProblem::NotChosen) => "no profile chosen",
        LeftOutReason::Reading(ReadingProblem::Profile(_)) => "the profile cannot be used",
        LeftOutReason::Reading(ReadingProblem::Zone(_)) => "the time zone cannot be used",
        LeftOutReason::NotOpen(_) => "not open",
    }
}
