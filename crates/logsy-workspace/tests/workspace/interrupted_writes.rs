//! Saves are transactions: an interrupted one leaves what was there.

use std::fs;

use logsy_workspace::{DocumentKind, IfPresent, Workspace, WorkspaceError};
use rusqlite::Connection;

use crate::support::{Folder, add, must, search};

#[test]
fn a_write_cut_off_half_way_is_undone_when_the_file_is_opened() {
    let folder = Folder::new();
    let path = folder.workspace();
    let mut workspace = must(Workspace::create(&path));
    for number in 0..40 {
        add(&mut workspace, &format!("{number:02}"), &"a".repeat(3_000));
    }
    drop(workspace);

    // A writer that reaches the disk before it commits, and the files as a
    // power cut at that moment would leave them.
    let writer = must(Connection::open(&path));
    must(writer.execute_batch(
        "PRAGMA cache_size = 1; BEGIN IMMEDIATE; UPDATE saved_documents SET text = 'lost';",
    ));
    let journal = folder.0.join("incident.logsy-journal");
    assert!(journal.exists(), "{:?}", folder.names());
    let crashed = Folder::new();
    must(fs::copy(&path, crashed.workspace()));
    must(fs::copy(&journal, crashed.0.join("incident.logsy-journal")));
    let on_disk = must(fs::read(crashed.workspace()));
    assert!(
        on_disk.windows(4).any(|bytes| bytes == b"lost"),
        "the half-written pages must be in the file for this test to mean anything"
    );
    drop(writer);

    let workspace = must(Workspace::open(&crashed.workspace()));
    for number in 0..40 {
        assert_eq!(
            search(&workspace, &format!("{number:02}")),
            Some("a".repeat(3_000))
        );
    }
}

#[test]
fn a_workspace_another_program_is_writing_is_reported_as_busy() {
    let folder = Folder::new();
    let path = folder.workspace();
    let mut workspace = must(Workspace::create(&path));
    add(&mut workspace, "errors", "first");
    let other = must(Connection::open(&path));
    must(other.execute_batch("BEGIN EXCLUSIVE"));

    let error = workspace
        .save_document(
            DocumentKind::SearchProfile,
            "errors",
            "second",
            IfPresent::Replace,
        )
        .expect_err("locked");
    assert!(matches!(error, WorkspaceError::Busy { .. }), "{error}");

    must(other.execute_batch("ROLLBACK"));
    assert_eq!(search(&workspace, "errors").as_deref(), Some("first"));
}
