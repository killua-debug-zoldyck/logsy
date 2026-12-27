//! Workspaces of schema version 2, as the second schema wrote them.

use std::fs;
use std::path::Path;

use logsy_model::FileGeneration;
use logsy_workspace::{SavedBookmark, SavedInvestigation, SavedMark, Workspace};
use rusqlite::Connection;

use crate::support::{Folder, load, must, plain, position};

/// Schema version 2, copied here so that a change of a released step would be
/// noticed.
const VERSION_2: &str = "
    CREATE TABLE saved_documents (kind TEXT NOT NULL, name TEXT NOT NULL, text TEXT NOT NULL,
         PRIMARY KEY (kind, name)) STRICT, WITHOUT ROWID;
    CREATE TABLE source_profiles (id INTEGER PRIMARY KEY, text TEXT NOT NULL) STRICT;
    CREATE TABLE sources (id INTEGER PRIMARY KEY, path TEXT NOT NULL, label TEXT NOT NULL,
         encoding TEXT NOT NULL, profile INTEGER REFERENCES source_profiles (id),
         time_zone TEXT, reference_year INTEGER, generation INTEGER NOT NULL) STRICT;
    CREATE TABLE source_evidence (source INTEGER PRIMARY KEY REFERENCES sources (id),
         volume INTEGER, file_id BLOB, length INTEGER NOT NULL, created INTEGER,
         modified INTEGER, tail_start INTEGER NOT NULL, tail_end INTEGER NOT NULL,
         tail_digest INTEGER NOT NULL) STRICT;
    CREATE TABLE tabs (position INTEGER PRIMARY KEY, kind TEXT NOT NULL,
         source INTEGER REFERENCES sources (id), active INTEGER NOT NULL) STRICT;
    CREATE TABLE source_views (tab INTEGER PRIMARY KEY REFERENCES tabs (position),
         paused INTEGER NOT NULL, lines_before INTEGER, anchor_generation INTEGER,
         anchor_line INTEGER, anchor_offset INTEGER, anchor_stale TEXT,
         selection_generation INTEGER, selection_anchor INTEGER,
         selection_active INTEGER) STRICT;
    CREATE TABLE timeline_views (tab INTEGER PRIMARY KEY REFERENCES tabs (position),
         all_sources INTEGER NOT NULL, from_seconds INTEGER, from_nanos INTEGER,
         until_seconds INTEGER, until_nanos INTEGER, severities TEXT, text TEXT,
         at_seconds INTEGER, at_nanos INTEGER) STRICT;
    CREATE TABLE timeline_sources (tab INTEGER NOT NULL REFERENCES timeline_views (tab),
         source INTEGER NOT NULL REFERENCES sources (id),
         PRIMARY KEY (tab, source)) STRICT, WITHOUT ROWID;
    PRAGMA application_id = 1279742809;
    PRAGMA user_version = 2;
    INSERT INTO saved_documents VALUES ('search_profile', 'mine', 'text');
    INSERT INTO source_profiles VALUES (1, 'schema_version = 1');
    INSERT INTO sources VALUES (0, 'C:\\a.log', 'a', 'utf-8', 1, 'UTC', 2026, 3);
    INSERT INTO source_evidence VALUES (0, 7, x'000102030405060708090a0b0c0d0e0f', 10, 1, 2,
         0, 10, -1);
    INSERT INTO tabs VALUES (0, 'source', 0, 1);
    INSERT INTO source_views VALUES (0, 1, 5, 3, 2, 9, NULL, NULL, NULL, NULL);";

fn version_2(path: &Path) {
    must(must(Connection::open(path)).execute_batch(VERSION_2));
}

#[test]
fn an_investigation_without_bookmarks_is_upgraded_whole() {
    let folder = Folder::new();
    let path = folder.workspace();
    version_2(&path);

    let mut investigation = load(&path);

    assert!(investigation.bookmarks.is_empty());
    let [source] = investigation.sources.as_slice() else {
        panic!("{investigation:?}");
    };
    assert_eq!(source.label, "a");
    assert_eq!(source.generation, FileGeneration::from_raw(3));
    assert_eq!(source.profile.as_deref(), Some("schema_version = 1"));
    assert!(source.evidence.is_some_and(|one| one.identity.id.is_some()));
    assert_eq!(
        (investigation.tabs.len(), investigation.active_tab),
        (1, Some(0))
    );

    investigation.bookmarks.push(SavedBookmark {
        source: 0,
        mark: SavedMark::Line(position(3, 1, 0)),
        digest: None,
        rewritten: false,
        annotation: Some("after the upgrade".to_owned()),
    });
    must(must(Workspace::open(&path)).save_investigation(&investigation));
    assert_eq!(load(&path), investigation);
}

#[test]
fn a_failed_upgrade_leaves_the_file_as_it_was() {
    let folder = Folder::new();
    let path = folder.workspace();
    version_2(&path);
    must(must(Connection::open(&path)).execute_batch("CREATE TABLE bookmarks (mine);"));
    let before = must(fs::read(&path));
    assert!(Workspace::open(&path).is_err());
    assert!(must(fs::read(&path)) == before, "the file was changed");
}

#[test]
fn the_released_steps_still_make_the_tables_they_made() {
    // Every table of the copy above, as a new workspace has it.
    let folder = Folder::new();
    let (old, new) = (folder.0.join("old"), folder.0.join("new"));
    version_2(&old);
    let empty = SavedInvestigation {
        sources: vec![plain(r"C:\a.log")],
        ..SavedInvestigation::default()
    };
    must(must(Workspace::create(&new)).save_investigation(&empty));
    let columns = |path: &Path| -> Vec<String> {
        let raw = must(Connection::open(path));
        let mut statement = must(raw.prepare(
            "SELECT t.name || '.' || c.name || ' ' || c.type || ' ' || c.\"notnull\" || ' ' || c.pk
             FROM sqlite_schema t, pragma_table_info(t.name) c
             WHERE t.type = 'table' AND t.name <> 'bookmarks' ORDER BY t.name, c.cid",
        ));
        let rows = must(statement.query_map([], |row| row.get(0)));
        rows.map(must).collect()
    };
    assert_eq!(columns(&old), columns(&new));
    assert!(columns(&old).len() > 40);
}
