//! Workspaces of schema version 1, as the first release wrote them.

use std::fs;
use std::path::Path;

use logsy_workspace::{
    DocumentKind, SavedInvestigation, WORKSPACE_SCHEMA_VERSION, Workspace, WorkspaceError,
};
use rusqlite::Connection;

use crate::support::{Folder, full, load, must};

/// Schema version 1, copied here so that a change of the released step would
/// be noticed.
const VERSION_1: &str = "
    CREATE TABLE saved_documents (
         kind TEXT NOT NULL,
         name TEXT NOT NULL,
         text TEXT NOT NULL,
         PRIMARY KEY (kind, name)
     ) STRICT, WITHOUT ROWID;
    PRAGMA application_id = 1279742809;
    PRAGMA user_version = 1;";

fn version_1(path: &Path) -> Connection {
    let raw = must(Connection::open(path));
    must(raw.execute_batch(VERSION_1));
    for number in 0..30 {
        must(raw.execute(
            "INSERT INTO saved_documents VALUES ('search_profile', ?1, ?2)",
            [format!("search {number:02}"), "x".repeat(500 + number)],
        ));
    }
    raw
}

fn version(path: &Path) -> i64 {
    let raw = must(Connection::open(path));
    must(raw.query_row("PRAGMA user_version", [], |row| row.get(0)))
}

#[test]
fn an_older_workspace_is_upgraded_with_its_documents() {
    let folder = Folder::new();
    let path = folder.workspace();
    drop(version_1(&path));

    let mut workspace = must(Workspace::open(&path));
    assert_eq!(
        must(workspace.investigation()),
        SavedInvestigation::default()
    );
    let investigation = full(&folder);
    must(workspace.save_investigation(&investigation));
    drop(workspace);

    assert_eq!(version(&path), i64::from(WORKSPACE_SCHEMA_VERSION));
    assert_eq!(load(&path), investigation);
    let workspace = must(Workspace::open(&path));
    let names = must(workspace.document_names(DocumentKind::SearchProfile));
    assert_eq!(names.len(), 30);
    for (number, name) in names.iter().enumerate() {
        let text = must(workspace.document(DocumentKind::SearchProfile, name));
        assert_eq!(text.map(|text| text.len()), Some(500 + number));
    }
}

#[test]
fn a_failed_upgrade_leaves_the_file_as_it_was() {
    let folder = Folder::new();
    let path = folder.workspace();
    // A later table of the new step is in the way, so its first tables are
    // created before it fails.
    let raw = version_1(&path);
    must(raw.execute_batch("CREATE TABLE timeline_sources (mine TEXT);"));
    drop(raw);
    let before = must(fs::read(&path));

    let error = Workspace::open(&path).expect_err("in the way");

    assert!(matches!(error, WorkspaceError::Database { .. }), "{error}");
    assert!(must(fs::read(&path)) == before, "the file was changed");
    assert_eq!(version(&path), 1);
}

#[test]
fn an_upgrade_while_another_program_writes_is_reported_and_can_be_repeated() {
    let folder = Folder::new();
    let path = folder.workspace();
    let raw = version_1(&path);
    must(raw.execute_batch("BEGIN IMMEDIATE"));
    let error = Workspace::open(&path).expect_err("busy");
    assert!(matches!(error, WorkspaceError::Busy { .. }), "{error}");
    must(raw.execute_batch("ROLLBACK"));
    drop(raw);
    drop(must(Workspace::open(&path)));
    assert_eq!(version(&path), i64::from(WORKSPACE_SCHEMA_VERSION));
}
