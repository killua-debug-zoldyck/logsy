use logsy_app::TabPlace;

use crate::support::{Folder, must, names, open, pause, paused_at, session, some, source_of};

#[test]
fn two_tabs_on_one_source_have_a_place_each() {
    let folder = Folder::new();
    let path = folder.write("a.log", "one\ntwo\nthree\n");
    let mut session = session();
    let first = open(&mut session, &[&path])[0];
    pause(&mut session, first, 2, 4);
    let second = some(must(session.another_tab(first)));
    assert_eq!(session.active(), Some(second));
    assert_eq!(session.sources().len(), 1);
    assert_eq!(source_of(&session, first), source_of(&session, second));
    assert_eq!(
        paused_at(&session, second),
        Some((2, false)),
        "as the first"
    );

    pause(&mut session, second, 3, 8);
    assert_eq!(paused_at(&session, first), Some((2, false)));
    assert_eq!(paused_at(&session, second), Some((3, false)));
}

#[test]
fn tabs_can_be_moved_and_shown() {
    let folder = Folder::new();
    let paths = ["a", "b", "c"].map(|name| folder.write(name, ""));
    let mut session = session();
    let tabs = open(&mut session, &paths.iter().collect::<Vec<_>>());
    session.move_tab(tabs[2], 0);
    assert_eq!(names(&session), ["*c", "a", "b"]);
    session.move_tab(tabs[0], 99);
    assert_eq!(names(&session), ["*c", "b", "a"]);
    session.activate(tabs[1]);
    assert_eq!(names(&session), ["c", "*b", "a"]);
}

#[test]
fn a_tab_that_is_gone_changes_nothing() {
    let folder = Folder::new();
    let path = folder.write("a", "");
    let mut session = session();
    let tab = open(&mut session, &[&path])[0];
    let gone = some(must(session.another_tab(tab)));
    session.close(gone);
    session.close(gone);
    session.activate(gone);
    session.move_tab(gone, 0);
    session.retry(gone);
    assert!(must(session.another_tab(gone)).is_none());
    assert!(session.source_tab_mut(gone).is_none());
    assert_eq!(names(&session), ["*a"]);
}

#[test]
fn a_new_tab_follows_the_newest_line() {
    let folder = Folder::new();
    let path = folder.write("a", "");
    let mut session = session();
    let tab = open(&mut session, &[&path])[0];
    let place = some(session.source_tab_mut(tab)).place_mut();
    assert!(matches!(
        place,
        TabPlace::Ready { follow, selection: None } if follow.is_following()
    ));
}
