use std::path::Path;

use logsy_platform::{DEFAULT_MAX_RECENT_FILES, MAX_RECENT_FILES_CEILING, RecentFilesLimit};

use crate::support::{limit, must, paths, used};

#[test]
fn the_last_file_used_comes_first() {
    let recent = used(20, &[r"C:\a.log", r"C:\b.log", r"\\server\logs\c.log"]);
    assert_eq!(
        paths(&recent),
        [r"\\server\logs\c.log", r"C:\b.log", r"C:\a.log"]
    );
}

#[test]
fn using_a_file_again_moves_it_to_the_front_once() {
    let mut recent = used(20, &[r"C:\a.log", r"C:\b.log", r"C:\c.log"]);
    // Windows paths ignore case; the newest spelling is kept.
    must(recent.used(Path::new(r"c:\A.LOG")));
    assert_eq!(paths(&recent), [r"c:\A.LOG", r"C:\c.log", r"C:\b.log"]);
}

#[test]
fn one_file_written_in_two_ways_is_listed_once() {
    let recent = used(20, &[r"C:\logs\app.log", r"C:\logs\old\..\app.log"]);
    assert_eq!(paths(&recent), [r"C:\logs\app.log"]);
    let recent = used(20, &["C:/logs/app.log", r"C:\logs\app.log"]);
    assert_eq!(paths(&recent), [r"C:\logs\app.log"]);
}

#[test]
fn a_relative_path_is_made_absolute() {
    let recent = used(20, &["app.log"]);
    let expected = must(std::path::absolute("app.log"));
    assert_eq!(recent.iter().collect::<Vec<_>>(), [expected.as_path()]);
}

#[test]
fn the_oldest_leaves_at_the_limit() {
    let recent = used(2, &[r"C:\a.log", r"C:\b.log", r"C:\c.log"]);
    assert_eq!(paths(&recent), [r"C:\c.log", r"C:\b.log"]);
}

#[test]
fn one_entry_or_all_can_be_removed() {
    let mut recent = used(20, &[r"C:\a.log", r"C:\b.log", r"C:\c.log"]);
    assert!(recent.remove(Path::new(r"C:\B.log")));
    assert!(!recent.remove(Path::new(r"C:\b.log")));
    assert_eq!(paths(&recent), [r"C:\c.log", r"C:\a.log"]);
    recent.clear();
    assert_eq!(recent.iter().count(), 0);
}

#[test]
fn the_limit_is_validated() {
    assert_eq!(RecentFilesLimit::default().get(), DEFAULT_MAX_RECENT_FILES);
    for good in [1, MAX_RECENT_FILES_CEILING] {
        assert_eq!(limit(good).get(), good);
    }
    for bad in [0, MAX_RECENT_FILES_CEILING + 1] {
        assert!(RecentFilesLimit::new(bad).is_err());
    }
}
