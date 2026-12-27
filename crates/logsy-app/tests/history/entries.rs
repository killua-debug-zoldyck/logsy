use std::path::Path;

use logsy_app::{
    DEFAULT_MAX_HISTORY_ENTRIES, HistoryError, HistoryLimit, MAX_HISTORY_ENTRIES_CEILING,
    SessionHistory, SourceState,
};
use logsy_io::EncodingChoice;
use logsy_model::SourceId;

use crate::support::{A, B, C, generation, must};

fn open(history: &mut SessionHistory, source: SourceId, path: &str) {
    must(history.opened(
        source,
        Path::new(path),
        EncodingChoice::Detect,
        generation(0),
    ));
}

/// Sources, most recently used first, with whether each is open.
fn listed(history: &SessionHistory) -> Vec<(SourceId, bool)> {
    history
        .iter()
        .map(|entry| (entry.source, matches!(entry.state, SourceState::Open)))
        .collect()
}

#[test]
fn closed_sources_stay_listed_with_their_last_generation() {
    let mut history = SessionHistory::default();
    open(&mut history, A, r"C:\a.log");
    open(&mut history, B, r"C:\b.log");
    must(history.closed(A, generation(3)));

    assert_eq!(listed(&history), [(B, true), (A, false)]);
    let closed = must(history.entry(A).ok_or("A is listed"));
    assert_eq!(closed.generation, generation(3));
    assert_eq!(closed.path, Path::new(r"C:\a.log"));
    assert_eq!(closed.choice, EncodingChoice::Detect);
}

#[test]
fn a_reopened_source_moves_to_the_front() {
    let mut history = SessionHistory::default();
    open(&mut history, A, r"C:\a.log");
    open(&mut history, B, r"C:\b.log");
    must(history.closed(A, generation(0)));
    must(history.reopened(A, generation(1)));
    assert_eq!(listed(&history), [(A, true), (B, true)]);
    let entry = must(history.entry(A).ok_or("A is listed"));
    assert_eq!(entry.generation, generation(1));
}

#[test]
fn one_path_opened_twice_is_two_sources() {
    let mut history = SessionHistory::default();
    open(&mut history, A, r"C:\a.log");
    open(&mut history, B, r"C:\a.log");
    assert_eq!(listed(&history), [(B, true), (A, true)]);
}

#[test]
fn a_change_that_does_not_fit_the_state_is_refused() {
    let mut history = SessionHistory::default();
    open(&mut history, A, r"C:\a.log");
    let again = history.opened(
        A,
        Path::new(r"C:\other.log"),
        EncodingChoice::Detect,
        generation(0),
    );
    assert_eq!(again, Err(HistoryError::AlreadyListed { source: A }));
    let unknown = Err(HistoryError::UnknownSource { source: B });
    assert_eq!(history.closed(B, generation(0)), unknown);
    assert_eq!(history.reopened(B, generation(0)), unknown);
    assert_eq!(
        history.reopened(A, generation(0)),
        Err(HistoryError::StillOpen { source: A })
    );
    assert_eq!(listed(&history), [(A, true)]);
}

#[test]
fn at_the_limit_the_oldest_closed_source_leaves_and_is_counted() {
    let mut history = SessionHistory::new(must(HistoryLimit::new(2)));
    open(&mut history, A, r"C:\a.log");
    open(&mut history, B, r"C:\b.log");
    must(history.closed(B, generation(0)));
    open(&mut history, C, r"C:\c.log");
    assert_eq!(listed(&history), [(C, true), (A, true)]);
    assert_eq!(history.forgotten(), 1);
}

#[test]
fn of_two_closed_sources_the_one_opened_first_leaves() {
    let mut history = SessionHistory::new(must(HistoryLimit::new(2)));
    open(&mut history, A, r"C:\a.log");
    open(&mut history, B, r"C:\b.log");
    // Closing order does not matter.
    must(history.closed(B, generation(0)));
    must(history.closed(A, generation(0)));
    open(&mut history, C, r"C:\c.log");
    assert_eq!(listed(&history), [(C, true), (B, false)]);
}

#[test]
fn open_sources_are_listed_beyond_the_limit() {
    let mut history = SessionHistory::new(must(HistoryLimit::new(1)));
    open(&mut history, A, r"C:\a.log");
    open(&mut history, B, r"C:\b.log");
    assert_eq!(listed(&history), [(B, true), (A, true)]);
    // Closing one brings the list back to its limit.
    must(history.closed(A, generation(0)));
    assert_eq!(listed(&history), [(B, true)]);
    assert_eq!(history.forgotten(), 1);
}

#[test]
fn the_limit_is_validated() {
    assert_eq!(HistoryLimit::default().get(), DEFAULT_MAX_HISTORY_ENTRIES);
    assert!(HistoryLimit::new(MAX_HISTORY_ENTRIES_CEILING).is_ok());
    for bad in [0, MAX_HISTORY_ENTRIES_CEILING + 1] {
        assert!(HistoryLimit::new(bad).is_err());
    }
}
