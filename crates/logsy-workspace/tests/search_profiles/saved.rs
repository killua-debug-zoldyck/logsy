use logsy_search::RegexLimits;
use logsy_workspace::{DocumentKind, IfPresent, SearchProfileError, Workspace, WorkspaceError};

use crate::support::{Folder, every_option, literal, must, profile};

#[test]
fn a_profile_is_saved_by_name_and_loaded_validated() {
    let folder = Folder::new();
    let path = folder.0.join("incident.logsy");
    let limits = RegexLimits::default();
    let original = every_option();
    let mut workspace = must(Workspace::create(&path));
    must(workspace.save_search_profile(&original, IfPresent::Refuse));
    drop(workspace);

    let workspace = must(Workspace::open(&path));
    assert_eq!(
        must(workspace.document_names(DocumentKind::SearchProfile)),
        ["Slow payments"]
    );
    let loaded = must(must(workspace.search_profile("Slow payments", &limits)).ok_or("saved"));
    assert_eq!(loaded.include(), original.include());
    assert_eq!(loaded.exclude(), original.exclude());
    assert!(must(workspace.search_profile("absent", &limits)).is_none());
}

#[test]
fn a_saved_profile_is_replaced_only_when_asked() {
    let folder = Folder::new();
    let limits = RegexLimits::default();
    let mut workspace = must(Workspace::create(&folder.0.join("incident.logsy")));
    must(workspace.save_search_profile(&every_option(), IfPresent::Refuse));
    let changed = profile("Slow payments", vec![literal("new")], Vec::new());

    assert!(matches!(
        workspace.save_search_profile(&changed, IfPresent::Refuse),
        Err(SearchProfileError::Workspace(
            WorkspaceError::NameTaken { .. }
        ))
    ));
    must(workspace.save_search_profile(&changed, IfPresent::Replace));

    let loaded = must(must(workspace.search_profile("Slow payments", &limits)).ok_or("saved"));
    assert_eq!(loaded.include(), [literal("new")]);
}

#[test]
fn a_saved_profile_this_version_cannot_read_is_refused_not_guessed() {
    let folder = Folder::new();
    let mut workspace = must(Workspace::create(&folder.0.join("incident.logsy")));
    must(workspace.save_document(
        DocumentKind::SearchProfile,
        "later",
        "schema_version = 2\nname = \"later\"\n",
        IfPresent::Refuse,
    ));
    let error = workspace
        .search_profile("later", &RegexLimits::default())
        .expect_err("newer");
    assert!(error.to_string().contains("newer"), "{error}");
}
