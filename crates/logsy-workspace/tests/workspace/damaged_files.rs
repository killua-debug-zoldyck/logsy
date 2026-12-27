use std::fs;
use std::path::Path;

use logsy_workspace::{
    DocumentKind, IfPresent, WORKSPACE_SCHEMA_VERSION, Workspace, WorkspaceError,
};
use rusqlite::Connection;

use crate::support::{Folder, add, must};

/// Opens a file that must be refused, and checks that it is not changed.
fn refused(path: &Path) -> WorkspaceError {
    let before = must(fs::read(path));
    let error = match Workspace::open(path) {
        Ok(_) => panic!("accepted"),
        Err(error) => error,
    };
    assert!(must(fs::read(path)) == before, "the file was changed");
    assert!(error.to_string().contains("incident.logsy"), "{error}");
    error
}

#[test]
fn a_file_that_is_not_a_workspace_is_refused_untouched() {
    let folder = Folder::new();
    let path = folder.workspace();
    for contents in [&b""[..], b"plain text", &[0; 4096], b"SQLite format 3\0"] {
        must(fs::write(&path, contents));
        let error = refused(&path);
        assert!(
            matches!(
                error,
                WorkspaceError::NotAWorkspace { .. } | WorkspaceError::Damaged { .. }
            ),
            "{error}"
        );
    }
    assert_eq!(folder.names(), ["incident.logsy"]);
}

#[test]
fn another_programs_database_is_refused_untouched() {
    let folder = Folder::new();
    let path = folder.workspace();
    let other = must(Connection::open(&path));
    must(other.execute_batch("CREATE TABLE contacts (name TEXT); PRAGMA user_version = 1;"));
    drop(other);
    assert!(matches!(
        refused(&path),
        WorkspaceError::NotAWorkspace { .. }
    ));
}

#[test]
fn a_newer_schema_is_refused_untouched() {
    let folder = Folder::new();
    let path = folder.workspace();
    drop(must(Workspace::create(&path)));
    let newer = WORKSPACE_SCHEMA_VERSION + 1;
    must(must(Connection::open(&path)).pragma_update(None, "user_version", newer));

    let error = refused(&path);

    assert!(
        matches!(error, WorkspaceError::NewerSchema { found, .. } if found == i64::from(newer)),
        "{error}"
    );
    assert!(error.to_string().contains("update Logsy"), "{error}");
}

#[test]
fn a_damaged_workspace_is_refused_untouched() {
    let folder = Folder::new();
    let path = folder.workspace();
    let mut workspace = must(Workspace::create(&path));
    for number in 0..50 {
        add(
            &mut workspace,
            &format!("search {number}"),
            &"x".repeat(2_000),
        );
    }
    drop(workspace);
    let whole = must(fs::read(&path));
    assert!(whole.len() > 5 * 4096);

    // Overwritten pages in the middle.
    let mut scribbled = whole.clone();
    scribbled[2 * 4096..4 * 4096].fill(0xA5);
    must(fs::write(&path, &scribbled));
    assert!(matches!(refused(&path), WorkspaceError::Damaged { .. }));

    // Cut short.
    must(fs::write(&path, &whole[..whole.len() / 2]));
    assert!(matches!(refused(&path), WorkspaceError::Damaged { .. }));
}

#[test]
fn code_planted_in_a_workspace_cannot_reach_beyond_plain_sql() {
    let folder = Folder::new();
    let path = folder.workspace();
    drop(must(Workspace::create(&path)));
    let raw = must(Connection::open(&path));
    // A trigger that uses a virtual table: refused in an untrusted schema.
    must(raw.execute_batch(
        "CREATE TABLE planted (value);
         CREATE TRIGGER plant AFTER INSERT ON saved_documents
         BEGIN INSERT INTO planted SELECT application_id FROM pragma_application_id; END;",
    ));
    drop(raw);

    let mut workspace = must(Workspace::open(&path));
    let saved = workspace.save_document(
        DocumentKind::SearchProfile,
        "errors",
        "text",
        IfPresent::Refuse,
    );

    assert!(
        matches!(saved, Err(WorkspaceError::Database { .. })),
        "{saved:?}"
    );
    assert_eq!(crate::support::search(&workspace, "errors"), None);
}
