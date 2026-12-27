use std::fs::{self, OpenOptions};
use std::os::windows::fs::OpenOptionsExt;
use std::path::Path;

use logsy_app::{FolderOutcome, SkipCause, open_folder};
use logsy_io::{OpenFailure, ReadError, ReadLimits};
use logsy_model::CancellationToken;
use logsy_platform::{SkipReason, WalkError};

use crate::support::{DenyReading, Folder, junction, must, names, open, options};

#[test]
fn files_that_cannot_be_opened_are_reported_and_do_not_stop_the_others() {
    let folder = Folder::new();
    let denied = folder.file("a-denied.log", b"secret\n");
    let locked = folder.file("b-locked.log", b"busy\n");
    folder.file("c.log", b"fine\n");
    let _deny = DenyReading::new(&denied);
    // No sharing at all, as some writers do.
    let _lock = must(OpenOptions::new().write(true).share_mode(0).open(&locked));

    let opened = open(&folder, &options(&["*.log"], false, 100));

    assert_eq!(names(&folder, &opened), ["c.log"]);
    let skipped: Vec<_> = opened
        .skipped
        .iter()
        .map(|entry| match &entry.cause {
            SkipCause::Open(ReadError::Open { reason, .. }) => (entry.path.clone(), *reason),
            other => panic!("unexpected cause {other:?}"),
        })
        .collect();
    assert_eq!(
        skipped,
        [
            (denied.clone(), OpenFailure::AccessDenied),
            (locked, OpenFailure::InUse)
        ]
    );
    assert!(
        opened.skipped[0].to_string().contains("a-denied.log"),
        "{}",
        opened.skipped[0]
    );
}

#[test]
fn a_file_that_vanishes_after_the_walk_is_reported() {
    let folder = Folder::new();
    folder.file("a.log", b"");
    let vanishing = folder.file("b.log", b"");

    let outcome = must(open_folder(
        &folder.0,
        &options(&[], false, 100),
        ReadLimits::default(),
        &CancellationToken::new(),
        |progress| {
            if progress.completed == 1 {
                must(fs::remove_file(&vanishing));
            }
        },
    ));

    let FolderOutcome::Completed(opened) = outcome else {
        panic!("nothing cancelled it");
    };
    assert_eq!(names(&folder, &opened), ["a.log"]);
    assert_eq!(opened.skipped.len(), 1);
    assert_eq!(opened.skipped[0].path, vanishing);
    assert!(matches!(
        opened.skipped[0].cause,
        SkipCause::Open(ReadError::Open {
            reason: OpenFailure::NotFound,
            ..
        })
    ));
}

#[test]
fn junctions_and_unlistable_folders_are_reported_not_followed() {
    let folder = Folder::new();
    let outside = Folder::new();
    outside.file("outside.log", b"");
    folder.file("app.log", b"");
    folder.file("private/hidden.log", b"");
    let private = folder.0.join("private");
    let link = folder.0.join("link");
    junction(&link, &outside.0);
    let deny = DenyReading::new(&private);

    let opened = open(&folder, &options(&["*.log"], true, 100));

    assert_eq!(names(&folder, &opened), ["app.log"]);
    let mut skipped: Vec<_> = opened
        .skipped
        .iter()
        .map(|entry| match &entry.cause {
            SkipCause::Walk(reason) => (entry.path.clone(), *reason),
            other => panic!("unexpected cause {other:?}"),
        })
        .collect();
    skipped.sort();
    assert_eq!(
        skipped,
        [
            (link.clone(), SkipReason::ReparsePoint),
            (private.clone(), SkipReason::AccessDenied)
        ]
    );
    for (entry, hint) in opened.skipped.iter().zip(["link", "private"]) {
        assert!(entry.to_string().contains(hint), "{entry}");
    }
    drop(deny);
    // Remove the junction before the folders, so cleanup never follows it.
    must(fs::remove_dir(&link));
}

#[test]
fn a_missing_folder_or_a_file_is_an_error() {
    let folder = Folder::new();
    let file = folder.file("app.log", b"");
    let open = |path: &Path| {
        open_folder(
            path,
            &options(&[], false, 100),
            ReadLimits::default(),
            &CancellationToken::new(),
            |_| {},
        )
    };
    assert!(matches!(
        open(&folder.0.join("absent")),
        Err(WalkError::Root { .. })
    ));
    assert!(matches!(open(&file), Err(WalkError::NotAFolder { .. })));
}
