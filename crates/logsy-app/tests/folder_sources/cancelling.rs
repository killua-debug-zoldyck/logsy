use std::fs;

use logsy_app::{FolderOutcome, Progress, open_folder};
use logsy_io::ReadLimits;
use logsy_model::CancellationToken;

use crate::support::{Folder, must, options};

#[test]
fn a_cancelled_walk_opens_nothing() {
    let folder = Folder::new();
    folder.file("a.log", b"");
    let cancel = CancellationToken::new();
    cancel.cancel();
    let mut reports = 0;

    let outcome = must(open_folder(
        &folder.0,
        &options(&[], false, 100),
        ReadLimits::default(),
        &cancel,
        |_| reports += 1,
    ));

    assert!(matches!(outcome, FolderOutcome::Cancelled));
    assert_eq!(reports, 0);
}

#[test]
fn cancelling_while_opening_stops_before_the_next_file() {
    let folder = Folder::new();
    for name in ["a.log", "b.log", "c.log"] {
        folder.file(name, b"");
    }
    let cancel = CancellationToken::new();
    let mut reports = Vec::new();

    let outcome = must(open_folder(
        &folder.0,
        &options(&[], false, 100),
        ReadLimits::default(),
        &cancel,
        |progress| {
            reports.push(progress);
            if progress.total.is_some() && progress.completed == 2 {
                cancel.cancel();
            }
        },
    ));

    assert!(matches!(outcome, FolderOutcome::Cancelled));
    // The files found, and then each one that was opened.
    let expected = [(3, None), (1, Some(3)), (2, Some(3))];
    assert_eq!(
        reports,
        expected.map(|(completed, total)| Progress { completed, total })
    );
    // Nothing stays open: an open handle would keep a deleted folder listed.
    must(fs::remove_dir_all(&folder.0));
    assert!(!folder.0.exists());
}
