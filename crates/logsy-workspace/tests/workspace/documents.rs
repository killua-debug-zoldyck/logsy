use logsy_workspace::{
    DocumentKind, IfPresent, MAX_DOCUMENT_LEN, MAX_DOCUMENT_NAME_CHARS, Workspace, WorkspaceError,
};
use rusqlite::Connection;

use crate::support::{Folder, add, must, search};

#[test]
fn documents_are_kept_by_kind_and_name() {
    let folder = Folder::new();
    let mut workspace = must(Workspace::create(&folder.workspace()));
    add(&mut workspace, "b", "search b");
    add(&mut workspace, "a", "search \"a\"\r\n日志\0end");
    must(workspace.save_document(
        DocumentKind::ParserProfile,
        "a",
        "profile a",
        IfPresent::Refuse,
    ));

    assert_eq!(
        must(workspace.document_names(DocumentKind::SearchProfile)),
        ["a", "b"]
    );
    assert_eq!(
        must(workspace.document_names(DocumentKind::ParserProfile)),
        ["a"]
    );
    assert!(must(workspace.document_names(DocumentKind::ChartConfiguration)).is_empty());
    assert_eq!(
        search(&workspace, "a").as_deref(),
        Some("search \"a\"\r\n日志\0end")
    );
    assert_eq!(search(&workspace, "A"), None, "names are exact");
}

#[test]
fn an_existing_document_is_replaced_only_when_asked() {
    let folder = Folder::new();
    let mut workspace = must(Workspace::create(&folder.workspace()));
    add(&mut workspace, "errors", "first");

    let refused = workspace
        .save_document(
            DocumentKind::SearchProfile,
            "errors",
            "second",
            IfPresent::Refuse,
        )
        .expect_err("the name is taken");
    assert!(
        matches!(&refused, WorkspaceError::NameTaken { name } if name == "errors"),
        "{refused}"
    );
    assert_eq!(search(&workspace, "errors").as_deref(), Some("first"));

    must(workspace.save_document(
        DocumentKind::SearchProfile,
        "errors",
        "second",
        IfPresent::Replace,
    ));
    assert_eq!(search(&workspace, "errors").as_deref(), Some("second"));
}

#[test]
fn deleting_removes_one_document() {
    let folder = Folder::new();
    let mut workspace = must(Workspace::create(&folder.workspace()));
    add(&mut workspace, "a", "1");
    add(&mut workspace, "b", "2");
    let kind = DocumentKind::SearchProfile;
    assert!(must(workspace.delete_document(kind, "a")));
    assert!(!must(workspace.delete_document(kind, "a")));
    assert!(!must(
        workspace.delete_document(DocumentKind::ParserProfile, "b")
    ));
    assert_eq!(must(workspace.document_names(kind)), ["b"]);
}

#[test]
fn names_and_sizes_are_checked() {
    let folder = Folder::new();
    let mut workspace = must(Workspace::create(&folder.workspace()));
    let mut save = |name: &str, text: &str| {
        workspace.save_document(DocumentKind::SearchProfile, name, text, IfPresent::Refuse)
    };
    let longest = "é".repeat(MAX_DOCUMENT_NAME_CHARS);
    for name in ["", "  ", "a\nb", " padded", &format!("{longest}x")] {
        assert!(
            matches!(save(name, ""), Err(WorkspaceError::InvalidName { .. })),
            "{name:?}"
        );
    }
    assert!(save(&longest, &"x".repeat(MAX_DOCUMENT_LEN)).is_ok());
    assert!(matches!(
        save("too long", &"x".repeat(MAX_DOCUMENT_LEN + 1)),
        Err(WorkspaceError::DocumentTooLarge { .. })
    ));
}

#[test]
fn an_oversized_or_invalid_document_in_the_file_is_an_error_not_a_crash() {
    let folder = Folder::new();
    let path = folder.workspace();
    drop(must(Workspace::create(&path)));
    let raw = must(Connection::open(&path));
    must(raw.execute(
        "INSERT INTO saved_documents (kind, name, text) VALUES
             ('search_profile', 'big', ?1),
             ('search_profile', 'not text', CAST(X'FFFE' AS TEXT)),
             ('from a later version', 'x', 'ignored')",
        [&"x".repeat(MAX_DOCUMENT_LEN + 1)],
    ));
    drop(raw);
    let workspace = must(Workspace::open(&path));
    assert!(matches!(
        workspace.document(DocumentKind::SearchProfile, "big"),
        Err(WorkspaceError::DocumentTooLarge { .. })
    ));
    assert!(matches!(
        workspace.document(DocumentKind::SearchProfile, "not text"),
        Err(WorkspaceError::Damaged { .. })
    ));
}
