use std::num::NonZeroUsize;

use logsy_app::{
    BookmarkError, BookmarkLimit, MAX_TABS_CEILING, SessionConfig, SessionError, TabLimit,
};
use logsy_workspace::{MAX_SAVED_SOURCES, MAX_SAVED_TABS};

use crate::support::{Folder, line, must, names, open, session_with};

#[test]
fn the_limit_is_validated_and_never_above_what_can_be_saved() {
    for wrong in [0, MAX_TABS_CEILING + 1, usize::MAX] {
        let refused = TabLimit::new(wrong);
        assert!(matches!(
            refused,
            Err(SessionError::InvalidTabLimit { requested }) if requested == wrong
        ));
    }
    assert_eq!(must(TabLimit::new(1)).get(), 1);
    let most = must(TabLimit::new(MAX_TABS_CEILING)).get();
    assert!(most <= MAX_SAVED_TABS.min(MAX_SAVED_SOURCES));
    assert!(TabLimit::default().get() <= most);
}

#[test]
fn a_full_session_refuses_another_tab_however_it_is_made() {
    let folder = Folder::new();
    let paths = ["a.log", "b.log", "c.log"].map(|name| folder.write(name, ""));
    let mut session = session_with(SessionConfig {
        tabs: must(TabLimit::new(2)),
        ..SessionConfig::default()
    });
    let tabs = open(&mut session, &[&paths[0], &paths[1]]);
    let full = |refused: Option<SessionError>| {
        assert!(matches!(
            refused,
            Some(SessionError::TooManyTabs { max: 2 })
        ));
    };
    full(session.open(&paths[2]).err());
    full(session.another_tab(tabs[0]).err());
    // What is open already needs no room.
    assert_eq!(must(session.open(&paths[0])), tabs[0]);

    session.close(tabs[0]);
    open(&mut session, &[&paths[2]]);
    full(session.reopen_closed().err());
    assert_eq!(names(&session), ["b.log", "*c.log"]);
    assert!(session.can_reopen(), "the closed tab is not lost");
}

#[test]
fn a_session_holds_at_most_the_bookmarks_its_config_allows() {
    assert_eq!(SessionConfig::default().bookmarks, BookmarkLimit::default());
    let folder = Folder::new();
    let path = folder.write("a.log", "one\ntwo\nthree\n");
    let mut session = session_with(SessionConfig {
        bookmarks: must(BookmarkLimit::new(2)),
        ..SessionConfig::default()
    });
    let tab = open(&mut session, &[&path])[0];
    let [first, second, third] = [(1, 0), (2, 4), (3, 8)].map(|(n, at)| line(&session, tab, n, at));

    must(session.bookmarks_mut().toggle(first));
    must(session.bookmarks_mut().toggle(second));
    assert_eq!(
        session.bookmarks_mut().toggle(third),
        Err(BookmarkError::TooMany { max: 2 })
    );
}

#[test]
fn a_folder_opens_as_many_files_as_tabs_unless_the_config_says_otherwise() {
    let tabs = must(TabLimit::new(3));
    let usual = session_with(SessionConfig {
        tabs,
        ..SessionConfig::default()
    });
    assert_eq!(usual.folder_file_limit(), 3);
    let set = session_with(SessionConfig {
        tabs,
        folder_files: NonZeroUsize::new(500),
        ..SessionConfig::default()
    });
    assert_eq!(set.folder_file_limit(), 500);
}
