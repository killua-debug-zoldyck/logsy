use std::path::Path;

use rusqlite::{Connection, TransactionBehavior};

use crate::WorkspaceError;

/// The workspace schema version this Logsy writes, kept in SQLite's
/// `user_version`.
pub const WORKSPACE_SCHEMA_VERSION: u32 = MIGRATIONS.len() as u32;

/// SQLite's `application_id` of a Logsy workspace: "LGSY" in ASCII.
const APPLICATION_ID: i32 = i32::from_be_bytes(*b"LGSY");

/// The step that brings the schema from version `i` to `i + 1`. Steps that
/// have been released never change: a later version adds one at the end.
const MIGRATIONS: &[&str] = &[
    // 1: the versioned documents saved with a workspace, each opaque to the
    // database. An unknown kind belongs to a later Logsy and is ignored.
    "CREATE TABLE saved_documents (
         kind TEXT NOT NULL,
         name TEXT NOT NULL,
         text TEXT NOT NULL,
         PRIMARY KEY (kind, name)
     ) STRICT, WITHOUT ROWID;",
    // 2: the saved investigation (ADR 0021): its sources, what is
    // known of their files, and its tabs with what each shows. Rust validates
    // every value, when saving and when reading.
    "CREATE TABLE source_profiles (
         id INTEGER PRIMARY KEY,
         text TEXT NOT NULL
     ) STRICT;
     CREATE TABLE sources (
         id INTEGER PRIMARY KEY,
         path TEXT NOT NULL,
         label TEXT NOT NULL,
         encoding TEXT NOT NULL,
         profile INTEGER REFERENCES source_profiles (id),
         time_zone TEXT,
         reference_year INTEGER,
         generation INTEGER NOT NULL
     ) STRICT;
     CREATE TABLE source_evidence (
         source INTEGER PRIMARY KEY REFERENCES sources (id),
         volume INTEGER,
         file_id BLOB,
         length INTEGER NOT NULL,
         created INTEGER,
         modified INTEGER,
         tail_start INTEGER NOT NULL,
         tail_end INTEGER NOT NULL,
         tail_digest INTEGER NOT NULL
     ) STRICT;
     CREATE TABLE tabs (
         position INTEGER PRIMARY KEY,
         kind TEXT NOT NULL,
         source INTEGER REFERENCES sources (id),
         active INTEGER NOT NULL
     ) STRICT;
     CREATE TABLE source_views (
         tab INTEGER PRIMARY KEY REFERENCES tabs (position),
         paused INTEGER NOT NULL,
         lines_before INTEGER,
         anchor_generation INTEGER,
         anchor_line INTEGER,
         anchor_offset INTEGER,
         anchor_stale TEXT,
         selection_generation INTEGER,
         selection_anchor INTEGER,
         selection_active INTEGER
     ) STRICT;
     CREATE TABLE timeline_views (
         tab INTEGER PRIMARY KEY REFERENCES tabs (position),
         all_sources INTEGER NOT NULL,
         from_seconds INTEGER,
         from_nanos INTEGER,
         until_seconds INTEGER,
         until_nanos INTEGER,
         severities TEXT,
         text TEXT,
         at_seconds INTEGER,
         at_nanos INTEGER
     ) STRICT;
     CREATE TABLE timeline_sources (
         tab INTEGER NOT NULL REFERENCES timeline_views (tab),
         source INTEGER NOT NULL REFERENCES sources (id),
         PRIMARY KEY (tab, source)
     ) STRICT, WITHOUT ROWID;",
    // 3: bookmarks with their notes (ADR 0022).
    "CREATE TABLE bookmarks (
         id INTEGER PRIMARY KEY,
         source INTEGER NOT NULL REFERENCES sources (id),
         kind TEXT NOT NULL,
         generation INTEGER NOT NULL,
         first_line INTEGER NOT NULL,
         line_count INTEGER,
         span_start INTEGER NOT NULL,
         span_end INTEGER,
         digest_end INTEGER,
         digest INTEGER,
         rewritten INTEGER NOT NULL,
         annotation TEXT
     ) STRICT;",
];

/// Writes the current schema into a new, empty database, in one transaction.
pub(crate) fn create_schema(connection: &mut Connection) -> rusqlite::Result<()> {
    migrate(connection, 0, MIGRATIONS)
}

/// Checks that the database is a sound workspace of a known version, before
/// anything is written, and then brings an older schema up to date.
pub(crate) fn prepare_schema(
    path: &Path,
    connection: &mut Connection,
) -> Result<(), WorkspaceError> {
    let failed = |error| WorkspaceError::from_database(path, error);
    let application: i32 = pragma(connection, "application_id").map_err(failed)?;
    let version: i64 = pragma(connection, "user_version").map_err(failed)?;
    let known = match usize::try_from(version) {
        Ok(version) if application == APPLICATION_ID && version > 0 => version,
        _ => {
            return Err(WorkspaceError::NotAWorkspace {
                path: path.to_owned(),
            });
        }
    };
    if known > MIGRATIONS.len() {
        return Err(WorkspaceError::NewerSchema {
            path: path.to_owned(),
            found: version,
            supported: WORKSPACE_SCHEMA_VERSION,
        });
    }
    let health: String = pragma(connection, "quick_check(1)").map_err(failed)?;
    if health != "ok" {
        return Err(WorkspaceError::Damaged {
            path: path.to_owned(),
            detail: health,
        });
    }
    if known < MIGRATIONS.len() {
        migrate(connection, known, MIGRATIONS).map_err(failed)?;
    }
    Ok(())
}

/// Applies `steps` from version `from` on, with the new version number, as
/// one transaction: all of them or none.
fn migrate(connection: &mut Connection, from: usize, steps: &[&str]) -> rusqlite::Result<()> {
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    for step in steps.iter().skip(from) {
        transaction.execute_batch(step)?;
    }
    transaction.pragma_update(None, "application_id", APPLICATION_ID)?;
    transaction.pragma_update(None, "user_version", steps.len() as i64)?;
    transaction.commit()
}

/// The first value of a pragma that returns one row.
fn pragma<T: rusqlite::types::FromSql>(
    connection: &Connection,
    pragma: &str,
) -> rusqlite::Result<T> {
    connection.query_row(&format!("PRAGMA {pragma}"), [], |row| row.get(0))
}

#[cfg(test)]
mod tests {
    use rusqlite::Connection;

    use super::{MIGRATIONS, create_schema, migrate, pragma};

    const SECOND: &str = "CREATE TABLE added (id INTEGER PRIMARY KEY) STRICT;";

    fn version(connection: &Connection) -> i64 {
        pragma(connection, "user_version").expect("version")
    }

    fn tables(connection: &Connection) -> i64 {
        let count = "SELECT count(*) FROM sqlite_schema WHERE type = 'table'";
        connection
            .query_row(count, [], |row| row.get(0))
            .expect("count")
    }

    #[test]
    fn a_migration_applies_only_the_missing_steps_and_keeps_the_data() {
        let mut connection = Connection::open_in_memory().expect("open");
        create_schema(&mut connection).expect("create");
        connection
            .execute(
                "INSERT INTO saved_documents VALUES ('search_profile', 'a', 'text')",
                [],
            )
            .expect("insert");
        let before = tables(&connection);
        let steps = [MIGRATIONS, &[SECOND]].concat();

        // Applying the first step again would fail: the table exists.
        migrate(&mut connection, MIGRATIONS.len(), &steps).expect("migrate");

        assert_eq!(version(&connection), steps.len() as i64);
        assert_eq!(tables(&connection), before + 1);
        let text: String = connection
            .query_row("SELECT text FROM saved_documents", [], |row| row.get(0))
            .expect("kept");
        assert_eq!(text, "text");
    }

    #[test]
    fn a_failing_migration_changes_nothing() {
        let mut connection = Connection::open_in_memory().expect("open");
        create_schema(&mut connection).expect("create");
        let before = tables(&connection);
        let steps = [MIGRATIONS, &[SECOND, "CREATE TABLE broken ("]].concat();

        assert!(migrate(&mut connection, MIGRATIONS.len(), &steps).is_err());

        assert_eq!(version(&connection), MIGRATIONS.len() as i64);
        assert_eq!(
            tables(&connection),
            before,
            "the step before it is undone too"
        );
    }
}
