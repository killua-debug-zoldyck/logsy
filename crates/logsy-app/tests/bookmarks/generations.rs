use logsy_app::{BookmarkError, Toggled};

use crate::support::{A, B, add, at, at_generation, generation, listed, must, two_sources};

#[test]
fn a_new_generation_flags_earlier_bookmarks_stale_and_changes_nothing_else() {
    let mut bookmarks = two_sources();
    add(&mut bookmarks, at(A, 10));
    add(&mut bookmarks, at(B, 10));

    must(bookmarks.generation_changed(A, generation(1)));

    assert_eq!(listed(&bookmarks), [(at(A, 10), true), (at(B, 10), false)]);
}

#[test]
fn the_same_line_number_in_the_new_generation_is_another_bookmark() {
    let mut bookmarks = two_sources();
    add(&mut bookmarks, at(A, 10));
    must(bookmarks.generation_changed(A, generation(1)));

    assert_eq!(
        must(bookmarks.toggle(at_generation(A, 1, 10))),
        Toggled::Added
    );

    assert_eq!(
        listed(&bookmarks),
        [(at(A, 10), true), (at_generation(A, 1, 10), false)]
    );
}

#[test]
fn navigation_skips_stale_bookmarks() {
    let mut bookmarks = two_sources();
    add(&mut bookmarks, at(A, 10));
    add(&mut bookmarks, at(A, 30));
    must(bookmarks.generation_changed(A, generation(1)));
    assert_eq!(bookmarks.next_after(A, 0), None);
    assert_eq!(bookmarks.previous_before(A, u64::MAX), None);

    add(&mut bookmarks, at_generation(A, 1, 20));
    assert_eq!(bookmarks.next_after(A, 0), Some(at_generation(A, 1, 20)));
    assert_eq!(
        bookmarks.previous_before(A, u64::MAX),
        Some(at_generation(A, 1, 20))
    );
}

#[test]
fn a_line_of_an_older_generation_cannot_be_toggled() {
    let mut bookmarks = two_sources();
    add(&mut bookmarks, at(A, 10));
    must(bookmarks.generation_changed(A, generation(1)));

    // The view has not caught up with the rotation yet.
    for line in [10, 11] {
        assert_eq!(
            bookmarks.toggle(at(A, line)),
            Err(BookmarkError::StaleGeneration {
                given: generation(0),
                current: generation(1)
            })
        );
    }
    assert_eq!(listed(&bookmarks), [(at(A, 10), true)]);
}

#[test]
fn a_stale_bookmark_can_be_removed_from_the_list() {
    let mut bookmarks = two_sources();
    add(&mut bookmarks, at(A, 10));
    must(bookmarks.generation_changed(A, generation(1)));

    assert!(bookmarks.remove(at(A, 10)));
    assert!(!bookmarks.remove(at(A, 10)));
    assert!(!bookmarks.remove(at(B, 10)));
    assert!(bookmarks.is_empty());
}

#[test]
fn generations_only_move_forward() {
    let mut bookmarks = two_sources();
    must(bookmarks.generation_changed(A, generation(2)));
    for raw in [1, 2] {
        assert_eq!(
            bookmarks.generation_changed(A, generation(raw)),
            Err(BookmarkError::StaleGeneration {
                given: generation(raw),
                current: generation(2)
            })
        );
    }
    bookmarks.close_source(B);
    assert_eq!(
        bookmarks.generation_changed(B, generation(1)),
        Err(BookmarkError::UnknownSource { source: B })
    );
}
