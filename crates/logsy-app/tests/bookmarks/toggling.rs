use logsy_app::{BookmarkError, Bookmarks, Toggled};

use crate::support::{A, B, add, at, at_generation, generation, listed, must, two_sources};

#[test]
fn toggling_a_line_twice_adds_then_removes_its_bookmark() {
    let mut bookmarks = two_sources();
    assert_eq!(must(bookmarks.toggle(at(A, 7))), Toggled::Added);
    assert_eq!(listed(&bookmarks), [(at(A, 7), false)]);
    assert_eq!(bookmarks.len(), 1);

    assert_eq!(must(bookmarks.toggle(at(A, 7))), Toggled::Removed);
    assert!(listed(&bookmarks).is_empty());
    assert!(bookmarks.is_empty());
}

#[test]
fn the_list_is_ordered_by_source_and_line_whatever_the_order_set() {
    let mut bookmarks = two_sources();
    for position in [at(B, 3), at(A, 900), at(A, 5), at(B, 1)] {
        add(&mut bookmarks, position);
    }
    let order: Vec<_> = listed(&bookmarks).into_iter().map(|(at, _)| at).collect();
    assert_eq!(order, [at(A, 5), at(A, 900), at(B, 1), at(B, 3)]);
}

#[test]
fn a_bookmark_keeps_its_whole_position() {
    let mut bookmarks = Bookmarks::default();
    must(bookmarks.open_source(A, generation(4)));
    let position = at_generation(A, 4, 12);
    add(&mut bookmarks, position);
    let kept = must(bookmarks.iter().next().ok_or("listed")).bookmark;
    assert_eq!(kept, position);
    assert_eq!(kept.offset.get(), 1_100);
}

#[test]
fn the_same_line_of_two_sources_is_two_bookmarks() {
    let mut bookmarks = two_sources();
    add(&mut bookmarks, at(A, 7));
    add(&mut bookmarks, at(B, 7));
    assert_eq!(must(bookmarks.toggle(at(A, 7))), Toggled::Removed);
    assert_eq!(listed(&bookmarks), [(at(B, 7), false)]);
}

#[test]
fn closing_a_source_discards_its_bookmarks_only() {
    let mut bookmarks = two_sources();
    add(&mut bookmarks, at(A, 1));
    add(&mut bookmarks, at(A, 2));
    add(&mut bookmarks, at(B, 3));

    bookmarks.close_source(A);

    assert_eq!(listed(&bookmarks), [(at(B, 3), false)]);
    assert_eq!(bookmarks.len(), 1);
    // Reopening starts empty.
    must(bookmarks.open_source(A, generation(0)));
    assert_eq!(bookmarks.len(), 1);
    bookmarks.close_source(A);
    bookmarks.close_source(A);
    assert_eq!(bookmarks.len(), 1);
}

#[test]
fn positions_that_name_no_line_are_refused() {
    let mut bookmarks = Bookmarks::default();
    assert_eq!(
        bookmarks.toggle(at(A, 1)),
        Err(BookmarkError::UnknownSource { source: A })
    );
    must(bookmarks.open_source(A, generation(0)));
    assert_eq!(
        bookmarks.open_source(A, generation(1)),
        Err(BookmarkError::AlreadyOpen { source: A })
    );
    assert_eq!(bookmarks.toggle(at(A, 0)), Err(BookmarkError::LineZero));
    assert!(bookmarks.is_empty());
}
