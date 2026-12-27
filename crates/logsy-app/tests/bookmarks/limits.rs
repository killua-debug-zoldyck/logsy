use logsy_app::{BookmarkError, BookmarkLimit, MAX_BOOKMARKS_CEILING, Toggled};

use crate::support::{A, B, add, at, at_generation, generation, must, with_limit};

#[test]
fn the_limit_covers_every_source_and_stale_bookmarks() {
    let mut bookmarks = with_limit(must(BookmarkLimit::new(2)));
    add(&mut bookmarks, at(A, 1));
    must(bookmarks.generation_changed(A, generation(1)));
    add(&mut bookmarks, at(B, 1));

    let refused = bookmarks.toggle(at_generation(A, 1, 5));
    assert_eq!(refused, Err(BookmarkError::TooMany { max: 2 }));
    let message = refused.map_err(|error| error.to_string()).err();
    let message = message.as_deref().unwrap_or_default();
    assert!(
        message.contains("remove some"),
        "says what to do: {message}"
    );
    assert!(
        message.contains("bookmarks.max_bookmarks") && message.contains("settings.toml"),
        "names the setting that raises it: {message}"
    );
    // At the limit, a bookmark can still be removed, which makes room.
    assert_eq!(must(bookmarks.toggle(at(B, 1))), Toggled::Removed);
    add(&mut bookmarks, at_generation(A, 1, 5));
    bookmarks.close_source(A);
    add(&mut bookmarks, at(B, 1));
    add(&mut bookmarks, at(B, 2));
    assert_eq!(bookmarks.len(), 2);
}

#[test]
fn the_limit_is_validated() {
    assert!(BookmarkLimit::new(1).is_ok());
    assert!(BookmarkLimit::new(MAX_BOOKMARKS_CEILING).is_ok());
    for requested in [0, MAX_BOOKMARKS_CEILING + 1] {
        assert_eq!(
            BookmarkLimit::new(requested),
            Err(BookmarkError::InvalidLimit {
                requested,
                max: MAX_BOOKMARKS_CEILING
            })
        );
    }
}
