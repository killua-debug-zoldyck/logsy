use std::fs;
use std::path::PathBuf;

use logsy_workspace::{WORKSPACE_SCHEMA_VERSION, Workspace, WorkspaceError};

use crate::support::{Folder, add, must, search};

#[test]
fn a_new_workspace_reopens_with_what_was_saved() {
    let folder = Folder::new();
    let path = folder.workspace();
    let mut workspace = must(Workspace::create(&path));
    add(&mut workspace, "errors", "text");
    drop(workspace);

    let workspace = must(Workspace::open(&path));
    assert_eq!(search(&workspace, "errors").as_deref(), Some("text"));
    assert_eq!(workspace.path(), path);
    drop(workspace);
    assert_eq!(folder.names(), ["incident.logsy"], "no side files stay");
}

#[test]
fn the_file_says_what_it_is_and_which_version() {
    let folder = Folder::new();
    let path = folder.workspace();
    drop(must(Workspace::create(&path)));
    let bytes = must(fs::read(&path));
    // SQLite's header: `user_version` at 60, `application_id` at 68.
    assert_eq!(bytes[60..64], WORKSPACE_SCHEMA_VERSION.to_be_bytes());
    assert_eq!(&bytes[68..72], b"LGSY");
}

#[test]
fn creating_never_replaces_anything() {
    let folder = Folder::new();
    let path = folder.workspace();
    must(fs::write(&path, "someone's file"));
    assert!(matches!(
        Workspace::create(&path),
        Err(WorkspaceError::AlreadyExists { .. })
    ));
    assert_eq!(must(fs::read_to_string(&path)), "someone's file");
    assert!(Workspace::create(&folder.0).is_err(), "a folder");
    assert!(
        Workspace::create(&folder.0.join("absent").join("new.logsy")).is_err(),
        "a folder that does not exist"
    );
    assert_eq!(folder.names(), ["incident.logsy"]);
}

#[test]
fn opening_a_missing_file_does_not_create_one() {
    let folder = Folder::new();
    let error = Workspace::open(&folder.workspace()).expect_err("missing");
    assert!(matches!(error, WorkspaceError::Missing { .. }), "{error}");
    assert!(error.to_string().contains("incident.logsy"), "{error}");
    assert!(folder.names().is_empty());
}

#[test]
fn a_path_longer_than_max_path_and_with_odd_characters_works() {
    let folder = Folder::new();
    let deep: PathBuf = (0..8)
        .map(|level| format!("a-folder-with-a-rather-long-name-{level}"))
        .collect();
    let deep = folder.0.join(deep);
    must(fs::create_dir_all(&deep));
    // `?`, `#` and `%` would mean something in an SQLite URI; `?` cannot be
    // in a Windows file name.
    let path = deep.join("Zürich #1 100%20 東京.logsy");
    assert!(path.as_os_str().len() > 280, "the test path is long");

    add(&mut must(Workspace::create(&path)), "errors", "text");

    let workspace = must(Workspace::open(&path));
    assert_eq!(search(&workspace, "errors").as_deref(), Some("text"));
    drop(workspace);
    let names: Vec<_> = must(fs::read_dir(&deep)).collect();
    assert_eq!(names.len(), 1);
}
