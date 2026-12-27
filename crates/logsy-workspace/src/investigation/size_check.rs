use rusqlite::Connection;

use super::cells::ReadFailure;
use super::state_check::{
    MAX_SAVED_LABEL_LEN, MAX_SAVED_PATH_LEN, MAX_SAVED_SOURCES, MAX_SAVED_TABS, MAX_SAVED_TEXT_LEN,
    StateProblem,
};
use super::stored_names::MAX_NAMES_LEN;
use crate::{MAX_ANNOTATION_LEN, MAX_DOCUMENT_LEN, MAX_SAVED_BOOKMARKS, MAX_SEARCH_PROFILE_LEN};

/// Bytes of a stored file ID.
const FILE_ID_LEN: usize = 16;

/// A table of the investigation, and how large it may be.
struct TableLimits {
    name: &'static str,
    max_rows: usize,
    /// Columns of variable length, each with its most bytes.
    columns: &'static [(&'static str, usize)],
}

const TABLES: [TableLimits; 8] = [
    TableLimits {
        name: "source_profiles",
        max_rows: MAX_SAVED_SOURCES,
        columns: &[("text", MAX_DOCUMENT_LEN)],
    },
    TableLimits {
        name: "sources",
        max_rows: MAX_SAVED_SOURCES,
        columns: &[
            ("path", MAX_SAVED_PATH_LEN),
            ("label", MAX_SAVED_LABEL_LEN),
            ("encoding", MAX_NAMES_LEN),
            ("time_zone", MAX_SAVED_LABEL_LEN),
        ],
    },
    TableLimits {
        name: "source_evidence",
        max_rows: MAX_SAVED_SOURCES,
        columns: &[("file_id", FILE_ID_LEN)],
    },
    TableLimits {
        name: "tabs",
        max_rows: MAX_SAVED_TABS,
        columns: &[("kind", MAX_NAMES_LEN)],
    },
    TableLimits {
        name: "source_views",
        max_rows: MAX_SAVED_TABS,
        columns: &[("anchor_stale", MAX_NAMES_LEN)],
    },
    TableLimits {
        name: "timeline_views",
        max_rows: MAX_SAVED_TABS,
        columns: &[
            ("severities", MAX_NAMES_LEN),
            ("text", MAX_SEARCH_PROFILE_LEN),
        ],
    },
    TableLimits {
        name: "timeline_sources",
        max_rows: MAX_SAVED_TABS * MAX_SAVED_SOURCES,
        columns: &[],
    },
    TableLimits {
        name: "bookmarks",
        max_rows: MAX_SAVED_BOOKMARKS,
        columns: &[("kind", MAX_NAMES_LEN), ("annotation", MAX_ANNOTATION_LEN)],
    },
];

/// Checks that every table of the investigation is a table with an allowed
/// number of rows and allowed lengths, without reading any text.
pub(crate) fn check_sizes(connection: &Connection) -> Result<(), ReadFailure> {
    let mut all_text = 0;
    for table in &TABLES {
        // Counting the rows of a planted view could take forever.
        let is_table: bool = connection.query_row(
            "SELECT count(*) = 1 FROM sqlite_schema WHERE type = 'table' AND name = ?1
             AND sql NOT LIKE 'CREATE VIRTUAL%'",
            [table.name],
            |row| row.get(0),
        )?;
        if !is_table {
            return Err(StateProblem::new(table.name, "it is not a table").into());
        }
        // One more than allowed is enough to refuse them.
        let bounded = format!(
            "(SELECT * FROM {} LIMIT {})",
            table.name,
            table.max_rows + 1
        );
        let rows: i64 =
            connection.query_row(&format!("SELECT count(*) FROM {bounded}"), [], |row| {
                row.get(0)
            })?;
        let rows = rows.unsigned_abs();
        if rows > table.max_rows as u64 {
            return Err(StateProblem::too_many(table.name, rows, table.max_rows).into());
        }
        for (column, max) in table.columns {
            let lengths = format!(
                "SELECT ifnull(max(octet_length({column})), 0),
                        ifnull(sum(octet_length({column})), 0) FROM {bounded}"
            );
            let (longest, total): (i64, i64) =
                connection.query_row(&lengths, [], |row| Ok((row.get(0)?, row.get(1)?)))?;
            let at = format!("{}.{column}", table.name);
            if longest.unsigned_abs() > *max as u64 {
                return Err(StateProblem::too_long(at, longest.unsigned_abs(), *max).into());
            }
            all_text += total.unsigned_abs();
        }
    }
    if all_text > MAX_SAVED_TEXT_LEN as u64 {
        let problem = StateProblem::too_long("the investigation", all_text, MAX_SAVED_TEXT_LEN);
        return Err(problem.into());
    }
    Ok(())
}
