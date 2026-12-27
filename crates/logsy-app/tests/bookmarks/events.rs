use logsy_app::{BookmarkError, LinePosition, Marked, Toggled};
use logsy_model::{ByteOffset, ByteSpan, EventRef, LineRange, Provenance};

use crate::support::{A, add, at, generation, listed, must, two_sources};

/// An event of `count` lines from line `first`, with the offsets that
/// `at` gives.
fn event(first: u64, count: u64) -> EventRef {
    let start = ByteOffset::new((first - 1) * 100);
    let end = ByteOffset::new((first + count - 1) * 100 - 1);
    let span = must(ByteSpan::new(start, end));
    EventRef::new(
        Provenance::new(A, generation(0), span),
        must(LineRange::new(first, count)),
    )
}

#[test]
fn an_event_is_bookmarked_with_all_its_lines() {
    let mut bookmarks = two_sources();
    assert_eq!(must(bookmarks.toggle(event(5, 3))), Toggled::Added);
    let marks: Vec<_> = bookmarks
        .iter()
        .map(|one| (one.marked, one.bookmark))
        .collect();
    assert_eq!(marks, [(Marked::Event(event(5, 3)), at(A, 5))]);
    assert_eq!(must(bookmarks.toggle(event(5, 3))), Toggled::Removed);
    assert!(bookmarks.is_empty());
}

#[test]
fn a_line_and_the_event_that_starts_there_are_two_bookmarks() {
    let mut bookmarks = two_sources();
    add(&mut bookmarks, at(A, 5));
    assert_eq!(must(bookmarks.toggle(event(5, 3))), Toggled::Added);
    assert_eq!(bookmarks.len(), 2);
    assert!(bookmarks.remove(at(A, 5)));
    assert_eq!(listed(&bookmarks), [(at(A, 5), false)]);
    assert!(bookmarks.remove(event(5, 3)));
    assert!(!bookmarks.remove(event(5, 3)));
}

#[test]
fn navigation_stops_once_at_a_line_with_two_bookmarks() {
    let mut bookmarks = two_sources();
    add(&mut bookmarks, at(A, 5));
    must(bookmarks.toggle(event(5, 3)));
    add(&mut bookmarks, at(A, 9));
    assert_eq!(bookmarks.next_after(A, 1), Some(at(A, 5)));
    assert_eq!(bookmarks.next_after(A, 5), Some(at(A, 9)));
    assert_eq!(bookmarks.previous_before(A, 9), Some(at(A, 5)));
    assert_eq!(bookmarks.previous_before(A, 5), None);
}

#[test]
fn an_event_of_another_generation_is_refused_and_goes_stale_like_a_line() {
    let mut bookmarks = two_sources();
    must(bookmarks.toggle(event(5, 3)));
    must(bookmarks.generation_changed(A, generation(1)));
    assert!(bookmarks.iter().all(|one| one.stale));
    assert!(matches!(
        bookmarks.toggle(event(7, 1)),
        Err(BookmarkError::StaleGeneration { .. })
    ));
}

#[test]
fn an_event_leads_to_its_first_line() {
    assert_eq!(Marked::Event(event(5, 3)).position(), at(A, 5));
    assert_eq!(LinePosition::from(event(5, 3)), at(A, 5));
}
