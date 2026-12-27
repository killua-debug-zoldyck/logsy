//! Workspaces that no Logsy wrote: every value is checked, and sizes are
//! checked before anything is read.

use std::fs;

use logsy_workspace::{MAX_SAVED_SOURCES, Workspace, WorkspaceError};
use rusqlite::Connection;

use crate::support::{Folder, full, must, saved};

/// The error of reading an investigation after `sql` was run on its file.
fn after(sql: &str) -> String {
    let folder = Folder::new();
    let path = folder.workspace();
    saved(&path, &full(&folder));
    let raw = must(Connection::open(&path));
    raw.execute_batch(&format!("PRAGMA foreign_keys = 0; {sql}"))
        .unwrap_or_else(|error| panic!("{sql}: {error}"));
    drop(raw);
    let before = must(fs::read(&path));
    let workspace = must(Workspace::open(&path));
    let error = match workspace.investigation() {
        Ok(_) => panic!("accepted: {sql}"),
        Err(error) => error,
    };
    assert!(matches!(error, WorkspaceError::Damaged { .. }), "{error}");
    drop(workspace);
    assert!(must(fs::read(&path)) == before, "the file was changed");
    error.to_string()
}

#[test]
fn every_value_that_no_logsy_writes_is_refused_by_name() {
    for (sql, word) in [
        (
            "UPDATE sources SET path = 'relative.log' WHERE id = 0",
            "sources[0].path",
        ),
        (
            "UPDATE sources SET path = 'C:\\a' || char(0) WHERE id = 1",
            "sources[1].path",
        ),
        (
            "UPDATE sources SET encoding = 'ebcdic' WHERE id = 0",
            "sources[0].encoding",
        ),
        (
            "UPDATE sources SET generation = -1 WHERE id = 0",
            "sources[0].generation",
        ),
        (
            "UPDATE sources SET generation = 4294967296 WHERE id = 0",
            "sources[0].generation",
        ),
        (
            "UPDATE sources SET reference_year = 99999999999 WHERE id = 0",
            "reference_year",
        ),
        (
            "UPDATE sources SET profile = 77 WHERE id = 0",
            "sources[0].profile",
        ),
        ("UPDATE sources SET id = 9 WHERE id = 2", "sources[2].id"),
        (
            "UPDATE source_evidence SET file_id = x'00' WHERE source = 0",
            "file_id",
        ),
        (
            "UPDATE source_evidence SET file_id = NULL WHERE source = 0",
            "file_id",
        ),
        (
            "UPDATE source_evidence SET length = -1 WHERE source = 0",
            "length",
        ),
        (
            "UPDATE source_evidence SET tail_start = 999 WHERE source = 0",
            "tail",
        ),
        (
            "UPDATE source_evidence SET source = 44 WHERE source = 0",
            "source_evidence",
        ),
        (
            "UPDATE tabs SET kind = 'game' WHERE position = 0",
            "tabs[0].kind",
        ),
        (
            "UPDATE tabs SET source = 12 WHERE position = 0",
            "tabs[0].source",
        ),
        (
            "UPDATE tabs SET source = NULL WHERE position = 0",
            "tabs[0].source",
        ),
        ("UPDATE tabs SET active = 1", "active"),
        ("UPDATE tabs SET active = 5 WHERE position = 2", "active"),
        ("DELETE FROM source_views WHERE tab = 0", "tabs[0]"),
        ("DELETE FROM timeline_views WHERE tab = 1", "tabs[1]"),
        (
            "UPDATE source_views SET anchor_line = 0 WHERE tab = 2",
            "anchor_line",
        ),
        (
            "UPDATE source_views SET anchor_line = NULL WHERE tab = 2",
            "anchor",
        ),
        (
            "UPDATE source_views SET anchor_stale = 'bored' WHERE tab = 2",
            "anchor_stale",
        ),
        ("UPDATE source_views SET paused = 0 WHERE tab = 2", "paused"),
        (
            "UPDATE source_views SET anchor_stale = 'truncated' WHERE tab = 0",
            "paused",
        ),
        (
            "UPDATE source_views SET selection_active = -2 WHERE tab = 2",
            "selection_active",
        ),
        (
            "UPDATE source_views SET selection_anchor = NULL WHERE tab = 2",
            "selection",
        ),
        (
            "UPDATE timeline_views SET from_nanos = 1000000000 WHERE tab = 1",
            "from",
        ),
        (
            "UPDATE timeline_views SET until_seconds = -9 WHERE tab = 1",
            "time",
        ),
        (
            "UPDATE timeline_views SET until_seconds = NULL WHERE tab = 1",
            "until",
        ),
        (
            "UPDATE timeline_views SET severities = 'warning purple' WHERE tab = 1",
            "severities",
        ),
        (
            "UPDATE timeline_sources SET source = 8 WHERE source = 2",
            "sources",
        ),
        (
            "UPDATE timeline_views SET all_sources = 1 WHERE tab = 1",
            "all_sources",
        ),
        (
            "UPDATE bookmarks SET kind = 'spot' WHERE id = 0",
            "bookmarks[0].kind",
        ),
        (
            "UPDATE bookmarks SET id = 70 WHERE id = 4",
            "bookmarks[4].id",
        ),
        (
            "UPDATE bookmarks SET source = 50 WHERE id = 4",
            "bookmarks[4].source",
        ),
        (
            "UPDATE bookmarks SET generation = -1 WHERE id = 0",
            "bookmarks[0].generation",
        ),
        (
            "UPDATE bookmarks SET first_line = 0 WHERE id = 0",
            "bookmarks[0].first_line",
        ),
        (
            "UPDATE bookmarks SET first_line = 99 WHERE id = 1",
            "bookmarks[2]",
        ),
        (
            "UPDATE bookmarks SET line_count = 0 WHERE id = 2",
            "bookmarks[2].line_count",
        ),
        (
            "UPDATE bookmarks SET line_count = NULL WHERE id = 2",
            "bookmarks[2]",
        ),
        (
            "UPDATE bookmarks SET line_count = 2 WHERE id = 0",
            "bookmarks[0]",
        ),
        (
            "UPDATE bookmarks SET span_end = 1 WHERE id = 2",
            "bookmarks[2].span_end",
        ),
        (
            "UPDATE bookmarks SET digest_end = 1 WHERE id = 1",
            "bookmarks[1].digest",
        ),
        (
            "UPDATE bookmarks SET digest = NULL WHERE id = 1",
            "bookmarks[1].digest",
        ),
        (
            "UPDATE bookmarks SET rewritten = 3 WHERE id = 0",
            "bookmarks[0].rewritten",
        ),
        (
            "UPDATE bookmarks SET annotation = '' WHERE id = 0",
            "bookmarks[0].annotation",
        ),
    ] {
        let message = after(sql);
        assert!(message.contains(word), "{word:?} not in {message}\n{sql}");
    }
}

#[test]
fn too_many_rows_and_too_long_texts_are_refused_unread() {
    let many = format!(
        "WITH RECURSIVE n(i) AS (SELECT 3 UNION ALL SELECT i + 1 FROM n WHERE i < {})
         INSERT INTO sources (id, path, label, encoding, generation)
         SELECT i, 'C:\\a.log', '', 'detect', 0 FROM n;",
        MAX_SAVED_SOURCES + 500
    );
    let message = after(&many);
    // Counting stopped at one more than allowed.
    let counted = format!("sources: there are {}, and at most", MAX_SAVED_SOURCES + 1);
    assert!(message.contains(&counted), "{message}");

    // Each text is allowed, and all of them together are not.
    let message = after(
        "WITH RECURSIVE n(i) AS (SELECT 100 UNION ALL SELECT i + 1 FROM n WHERE i < 170)
         INSERT INTO source_profiles SELECT i, printf('%.*c', 1000000, 'x') FROM n;",
    );
    assert!(message.contains("the investigation"), "{message}");

    for (sql, word) in [
        (
            "UPDATE sources SET label = printf('%.*c', 50000000, 'x') WHERE id = 0",
            "label",
        ),
        (
            "UPDATE sources SET path = 'C:\\' || printf('%.*c', 50000000, 'x') WHERE id = 0",
            "path",
        ),
        (
            "UPDATE bookmarks SET annotation = printf('%.*c', 50000000, 'x') WHERE id = 0",
            "bookmarks.annotation",
        ),
        (
            "UPDATE source_profiles SET text = printf('%.*c', 50000000, 'x')",
            "source_profiles",
        ),
        (
            "UPDATE timeline_views SET text = printf('%.*c', 50000000, 'x') WHERE tab = 1",
            "text",
        ),
        (
            "UPDATE timeline_views SET severities = printf('%.*c', 50000000, 'x') WHERE tab = 1",
            "severities",
        ),
    ] {
        let message = after(sql);
        assert!(
            message.contains(word) && message.contains("at most"),
            "{message}"
        );
    }
}

#[test]
fn a_view_in_place_of_a_table_is_refused_without_running_it() {
    // Reading the only row of this view would never end.
    let folder = Folder::new();
    let path = folder.workspace();
    saved(&path, &full(&folder));
    let raw = must(Connection::open(&path));
    must(raw.execute_batch(
        "DROP TABLE source_evidence;
         CREATE VIEW source_evidence AS
         WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n)
         SELECT count(*) AS source FROM n;",
    ));
    drop(raw);
    let started = std::time::Instant::now();
    let error = must(Workspace::open(&path))
        .investigation()
        .expect_err("a view");
    assert!(matches!(error, WorkspaceError::Damaged { .. }), "{error}");
    assert!(error.to_string().contains("source_evidence"), "{error}");
    assert!(started.elapsed().as_secs() < 5);
}

#[test]
fn a_value_of_another_type_is_refused() {
    // STRICT tables prevent this; a planted table need not be strict.
    let folder = Folder::new();
    let path = folder.workspace();
    saved(&path, &full(&folder));
    let raw = must(Connection::open(&path));
    must(raw.execute_batch(
        "PRAGMA foreign_keys = 0;
         DROP TABLE sources;
         CREATE TABLE sources (id, path, label, encoding, profile, time_zone, reference_year,
                               generation);
         INSERT INTO sources VALUES (0, 5.5, x'00', 'detect', NULL, NULL, NULL, 0);",
    ));
    drop(raw);
    let error = must(Workspace::open(&path))
        .investigation()
        .expect_err("types");
    assert!(matches!(error, WorkspaceError::Damaged { .. }), "{error}");
}
