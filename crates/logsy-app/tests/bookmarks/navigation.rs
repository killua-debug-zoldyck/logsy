use logsy_app::Bookmarks;

use crate::support::{A, B, add, at, two_sources};

fn bookmarked() -> Bookmarks {
    let mut bookmarks = two_sources();
    for position in [at(A, 10), at(A, 20), at(A, 30), at(B, 15)] {
        add(&mut bookmarks, position);
    }
    bookmarks
}

#[test]
fn next_goes_to_the_first_bookmark_after_the_line() {
    let bookmarks = bookmarked();
    assert_eq!(bookmarks.next_after(A, 0), Some(at(A, 10)));
    assert_eq!(bookmarks.next_after(A, 10), Some(at(A, 20)));
    assert_eq!(bookmarks.next_after(A, 25), Some(at(A, 30)));
    assert_eq!(
        bookmarks.next_after(A, 30),
        None,
        "no wrapping, no source B"
    );
    assert_eq!(bookmarks.next_after(A, u64::MAX), None);
}

#[test]
fn previous_goes_to_the_last_bookmark_before_the_line() {
    let bookmarks = bookmarked();
    assert_eq!(bookmarks.previous_before(A, u64::MAX), Some(at(A, 30)));
    assert_eq!(bookmarks.previous_before(A, 30), Some(at(A, 20)));
    assert_eq!(bookmarks.previous_before(A, 15), Some(at(A, 10)));
    assert_eq!(bookmarks.previous_before(A, 10), None, "no wrapping");
    assert_eq!(bookmarks.previous_before(A, 0), None);
}

#[test]
fn a_source_without_bookmarks_or_not_open_has_nowhere_to_go() {
    let mut bookmarks = two_sources();
    assert_eq!(bookmarks.next_after(A, 0), None);
    bookmarks.close_source(A);
    assert_eq!(bookmarks.next_after(A, 0), None);
    assert_eq!(bookmarks.previous_before(A, 9), None);
}
