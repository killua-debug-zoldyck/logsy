use logsy_model::{ByteOffset, SourceId};
use logsy_search::{SearchMatch, SearchResults, SourceMatch};

/// The way from one match to another, or from one bookmark to another.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    /// To the next one in the file.
    Next,
    /// To the one before.
    Previous,
}

/// Where a step starts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum StepFrom {
    /// A place in the file. A match that starts right there is the next one.
    Place(ByteOffset),
    /// A match, or selected text, that starts there: the next match starts
    /// behind it.
    Behind(ByteOffset),
}

/// What to say about the last step.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StepNotice {
    /// There was no further match, so it is the first one of the file.
    WentOnFromStart,
    /// There was no earlier match, so it is the last one of the file.
    WentOnFromEnd,
    /// No further match is known yet, and the search still runs.
    NoneFurtherYet,
    /// No further match is known, and the search was ended before the end of
    /// the file, or kept only the first matches.
    NoneFurtherKnown,
    /// There is no earlier match, and the last one is not known.
    NoneEarlier,
    /// Nothing was found.
    NoMatch,
    /// The results are of an older file; nothing goes there.
    Stale,
}

/// How much of the file's matches the results hold.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Known {
    /// All of them.
    All,
    /// More may come.
    SoFar,
    /// Not all, and no more will come.
    Part,
}

/// The match one step from `from`, if there is one to go to, and what to say.
pub(super) fn step(
    results: &SearchResults,
    source: SourceId,
    known: Known,
    from: StepFrom,
    step: Step,
) -> (Option<SearchMatch>, Option<StepNotice>) {
    let only = |found: SourceMatch| found.found;
    let near = match (step, from) {
        (Step::Next, StepFrom::Behind(offset)) => results.next_after(source, offset),
        (Step::Next, StepFrom::Place(offset)) => match offset.get().checked_sub(1) {
            Some(before) => results.next_after(source, ByteOffset::new(before)),
            None => results.first(),
        },
        (Step::Previous, StepFrom::Behind(offset) | StepFrom::Place(offset)) => {
            results.previous_before(source, offset)
        }
    };
    if let Some(near) = near {
        return (Some(near.found), None);
    }
    match (step, known) {
        (_, Known::All) if results.total() == 0 => (None, Some(StepNotice::NoMatch)),
        (Step::Next, Known::All) => (results.first().map(only), Some(StepNotice::WentOnFromStart)),
        (Step::Previous, Known::All) => (results.last().map(only), Some(StepNotice::WentOnFromEnd)),
        (Step::Next, Known::SoFar) => (None, Some(StepNotice::NoneFurtherYet)),
        (Step::Next, Known::Part) => (None, Some(StepNotice::NoneFurtherKnown)),
        (Step::Previous, Known::SoFar | Known::Part) => (None, Some(StepNotice::NoneEarlier)),
    }
}
