use logsy_app::{BookmarkError, Bookmarks};
use logsy_workspace::MAX_ANNOTATION_LEN;

use crate::support::{A, B, add, at, generation, listed, must, two_sources};

fn note(bookmarks: &Bookmarks, line: u64) -> Option<String> {
    bookmarks
        .iter()
        .find(|one| one.bookmark == at(A, line))
        .and_then(|one| one.annotation.map(str::to_owned))
}

#[test]
fn a_bookmark_keeps_any_text_exactly_until_it_is_replaced_or_removed() {
    let mut bookmarks = two_sources();
    add(&mut bookmarks, at(A, 1));
    assert_eq!(note(&bookmarks, 1), None);
    let odd = " first\r\nsecond\t\u{0} 東京 😀 \u{202e} ";
    must(bookmarks.annotate(at(A, 1), odd));
    assert_eq!(note(&bookmarks, 1).as_deref(), Some(odd));
    must(bookmarks.annotate(at(A, 1), "new"));
    assert_eq!(note(&bookmarks, 1).as_deref(), Some("new"));
    // An empty note is no note.
    must(bookmarks.annotate(at(A, 1), ""));
    assert_eq!(note(&bookmarks, 1), None);
}

#[test]
fn toggling_never_throws_a_note_away() {
    let mut bookmarks = two_sources();
    add(&mut bookmarks, at(A, 1));
    must(bookmarks.annotate(at(A, 1), "keep me"));
    assert_eq!(bookmarks.toggle(at(A, 1)), Err(BookmarkError::Annotated));
    assert_eq!(note(&bookmarks, 1).as_deref(), Some("keep me"));
    // Removing it is an explicit request.
    assert!(bookmarks.remove(at(A, 1)));
    assert!(bookmarks.is_empty());
}

#[test]
fn a_stale_bookmark_keeps_its_note_and_can_get_another() {
    let mut bookmarks = two_sources();
    add(&mut bookmarks, at(A, 1));
    must(bookmarks.annotate(at(A, 1), "before"));
    must(bookmarks.generation_changed(A, generation(1)));
    assert_eq!(note(&bookmarks, 1).as_deref(), Some("before"));
    must(bookmarks.annotate(at(A, 1), "rotated since"));
    assert_eq!(note(&bookmarks, 1).as_deref(), Some("rotated since"));
    assert_eq!(listed(&bookmarks), [(at(A, 1), true)]);
}

#[test]
fn a_note_needs_a_bookmark_and_has_a_longest_length() {
    let mut bookmarks = two_sources();
    let missing = Err(BookmarkError::NoBookmark);
    assert_eq!(bookmarks.annotate(at(A, 1), "x"), missing);
    assert_eq!(bookmarks.annotate(at(B, 1), "x"), missing);
    add(&mut bookmarks, at(A, 1));
    // Bytes count, not characters.
    let longest = "é".repeat(MAX_ANNOTATION_LEN / 2);
    must(bookmarks.annotate(at(A, 1), &longest));
    let refused = bookmarks.annotate(at(A, 1), &format!("{longest}x"));
    assert_eq!(
        refused,
        Err(BookmarkError::AnnotationTooLong {
            len: MAX_ANNOTATION_LEN + 1,
            max: MAX_ANNOTATION_LEN
        })
    );
    assert_eq!(note(&bookmarks, 1), Some(longest));
}
