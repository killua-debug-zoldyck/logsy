use std::collections::HashMap;
use std::path::PathBuf;

use logsy_io::SourceEvidence;
use logsy_model::FileGeneration;
use logsy_parser::TimeRange;
use rusqlite::Connection;

use super::bookmark_rows::read_bookmark;
use super::cells::{Cells, ReadFailure};
use super::size_check::check_sizes;
use super::state_check::StateProblem;
use super::stored_evidence::read_evidence;
use super::stored_names::{
    SOURCE_TAB, TIMELINE_TAB, encoding_named, reset_named, severities_named,
};
use crate::{
    SavedInvestigation, SavedPause, SavedPosition, SavedSelection, SavedSource, SavedSourceView,
    SavedTab, SavedTimelineView, Workspace, WorkspaceError,
};

/// The saved investigation.
impl Workspace {
    /// Reads the saved investigation; an empty one if none was saved.
    ///
    /// A workspace is untrusted. The number of rows and the length of every
    /// text are checked before they are read, and every value after that, so
    /// what is returned is what [`save_investigation`](Self::save_investigation)
    /// would accept. No path of a source is opened or looked up: see
    /// [`SavedInvestigation::paths`].
    ///
    /// # Errors
    ///
    /// Returns [`WorkspaceError::Damaged`], naming the table and column, for
    /// content that no Logsy writes, and the errors of reading the workspace.
    pub fn investigation(&self) -> Result<SavedInvestigation, WorkspaceError> {
        load(&self.connection).map_err(|failure| match failure {
            ReadFailure::Database(error) => self.database_error(error),
            ReadFailure::Problem(problem) => WorkspaceError::Damaged {
                path: self.path().to_owned(),
                detail: format!("{}: {}", problem.at, problem.reason),
            },
        })
    }
}

fn load(connection: &Connection) -> Result<SavedInvestigation, ReadFailure> {
    // One transaction, so that another program's save cannot come between two
    // tables. It only reads and ends when it is dropped.
    let transaction = connection.unchecked_transaction()?;
    check_sizes(&transaction)?;
    let sources = load_sources(&transaction)?;
    let (tabs, active_tab) = load_tabs(&transaction)?;
    let bookmarks = rows(
        &transaction,
        "SELECT * FROM bookmarks ORDER BY id",
        |place, row| {
            let cells = Cells::new(row, format!("bookmarks[{place}]"));
            read_bookmark(&cells, place)
        },
    )?;
    let investigation = SavedInvestigation {
        sources,
        tabs,
        active_tab,
        bookmarks,
    };
    investigation.check()?;
    Ok(investigation)
}

/// Every row of `sql` as `read` makes it, with its place.
fn rows<T>(
    connection: &Connection,
    sql: &str,
    mut read: impl FnMut(usize, &rusqlite::Row<'_>) -> Result<T, ReadFailure>,
) -> Result<Vec<T>, ReadFailure> {
    let mut statement = connection.prepare(sql)?;
    let mut rows = statement.query([])?;
    let mut read_rows = Vec::new();
    while let Some(row) = rows.next()? {
        read_rows.push(read(read_rows.len(), row)?);
    }
    Ok(read_rows)
}

fn load_sources(connection: &Connection) -> Result<Vec<SavedSource>, ReadFailure> {
    let profiles = rows(
        connection,
        "SELECT id, text FROM source_profiles",
        |_, row| Ok((row.get(0)?, row.get(1)?)),
    )?;
    let profiles: HashMap<i64, String> = profiles.into_iter().collect();
    let evidence = rows(connection, "SELECT * FROM source_evidence", |_, row| {
        let source: i64 = row.get("source")?;
        let cells = Cells::new(row, format!("source_evidence[{source}]"));
        Ok((source, read_evidence(&cells)?))
    })?;
    let mut evidence: HashMap<i64, SourceEvidence> = evidence.into_iter().collect();

    let sources = rows(
        connection,
        "SELECT * FROM sources ORDER BY id",
        |place, row| {
            let cells = Cells::new(row, format!("sources[{place}]"));
            let id: i64 = cells.value("id")?;
            if usize::try_from(id) != Ok(place) {
                return Err(cells.problem("id", "sources are numbered from 0 without gaps"));
            }
            let profile: Option<i64> = cells.value("profile")?;
            let profile = match profile {
                None => None,
                Some(id) => Some(
                    profiles
                        .get(&id)
                        .cloned()
                        .ok_or_else(|| cells.problem("profile", "there is no such profile"))?,
                ),
            };
            Ok(SavedSource {
                path: PathBuf::from(cells.value::<String>("path")?),
                label: cells.value("label")?,
                encoding: cells.named("encoding", encoding_named)?,
                profile,
                time_zone: cells.value("time_zone")?,
                reference_year: cells.optional_number("reference_year")?,
                generation: FileGeneration::from_raw(cells.number("generation")?),
                evidence: evidence.remove(&id),
            })
        },
    )?;
    if !evidence.is_empty() {
        return Err(orphan("source_evidence", "source").into());
    }
    Ok(sources)
}

fn load_tabs(connection: &Connection) -> Result<(Vec<SavedTab>, Option<usize>), ReadFailure> {
    let mut source_views: HashMap<i64, SavedSourceView> =
        rows(connection, "SELECT * FROM source_views", |_, row| {
            let tab: i64 = row.get("tab")?;
            let cells = Cells::new(row, format!("tabs[{tab}]"));
            Ok((tab, read_source_view(&cells)?))
        })?
        .into_iter()
        .collect();
    let mut shown: HashMap<i64, Vec<usize>> = HashMap::new();
    rows(
        connection,
        "SELECT tab, source FROM timeline_sources ORDER BY tab, source",
        |_, row| {
            let tab: i64 = row.get("tab")?;
            let cells = Cells::new(row, format!("tabs[{tab}]"));
            shown.entry(tab).or_default().push(cells.number("source")?);
            Ok(())
        },
    )?;
    let mut timeline_views: HashMap<i64, SavedTimelineView> =
        rows(connection, "SELECT * FROM timeline_views", |_, row| {
            let tab: i64 = row.get("tab")?;
            let cells = Cells::new(row, format!("tabs[{tab}]"));
            Ok((tab, read_timeline_view(&cells, shown.remove(&tab))?))
        })?
        .into_iter()
        .collect();

    let mut active_tab = None;
    let tabs = rows(
        connection,
        "SELECT * FROM tabs ORDER BY position",
        |place, row| {
            let cells = Cells::new(row, format!("tabs[{place}]"));
            let position: i64 = cells.value("position")?;
            if usize::try_from(position) != Ok(place) {
                return Err(cells.problem("position", "tabs are numbered from 0 without gaps"));
            }
            if cells.flag("active")? && active_tab.replace(place).is_some() {
                return Err(cells.problem("active", "another tab is active already"));
            }
            let missing = || cells.problem("kind", "what the tab showed is missing");
            let kind: String = cells.value("kind")?;
            match kind.as_str() {
                SOURCE_TAB => Ok(SavedTab::Source {
                    source: cells.number("source")?,
                    view: source_views.remove(&position).ok_or_else(missing)?,
                }),
                TIMELINE_TAB => {
                    let view = timeline_views.remove(&position);
                    Ok(SavedTab::Timeline(view.ok_or_else(missing)?))
                }
                _ => Err(cells.problem("kind", "it is not a kind of tab that Logsy writes")),
            }
        },
    )?;
    if !source_views.is_empty() {
        return Err(orphan("source_views", "tab").into());
    }
    if !timeline_views.is_empty() || !shown.is_empty() {
        return Err(orphan("timeline_views", "tab").into());
    }
    Ok((tabs, active_tab))
}

/// Rows of `table` that belong to nothing.
fn orphan(table: &str, owner: &str) -> StateProblem {
    StateProblem::new(table, format!("a row belongs to no {owner}"))
}

fn read_source_view(cells: &Cells<'_, '_>) -> Result<SavedSourceView, ReadFailure> {
    let anchor = match (
        cells.optional_generation("anchor_generation")?,
        cells.optional_number("anchor_line")?,
        cells.optional_offset("anchor_offset")?,
    ) {
        (None, None, None) => None,
        (Some(generation), Some(line), Some(offset)) => Some(SavedPosition {
            generation,
            line,
            offset,
        }),
        _ => return Err(cells.problem("anchor", "part of it is missing")),
    };
    let stale = cells.optional_named("anchor_stale", reset_named)?;
    let lines_before = cells.optional_number("lines_before")?;
    let paused = match (cells.flag("paused")?, lines_before) {
        (true, Some(lines_before)) => Some(SavedPause {
            anchor,
            stale,
            lines_before,
        }),
        (false, None) if anchor.is_none() && stale.is_none() => None,
        _ => return Err(cells.problem("paused", "it does not fit the rest of the view")),
    };
    let selection = match (
        cells.optional_generation("selection_generation")?,
        cells.optional_offset("selection_anchor")?,
        cells.optional_offset("selection_active")?,
    ) {
        (None, None, None) => None,
        (Some(generation), Some(anchor), Some(active)) => Some(SavedSelection {
            generation,
            anchor,
            active,
        }),
        _ => return Err(cells.problem("selection", "part of it is missing")),
    };
    Ok(SavedSourceView { paused, selection })
}

fn read_timeline_view(
    cells: &Cells<'_, '_>,
    shown: Option<Vec<usize>>,
) -> Result<SavedTimelineView, ReadFailure> {
    let sources = match (cells.flag("all_sources")?, shown) {
        (true, None) => None,
        (true, Some(_)) => {
            return Err(cells.problem("all_sources", "single sources are listed as well"));
        }
        (false, shown) => Some(shown.unwrap_or_default()),
    };
    let time = match (cells.instant("from")?, cells.instant("until")?) {
        (None, None) => None,
        (Some(from), Some(until)) => Some(
            TimeRange::new(from, until)
                .map_err(|_| cells.problem("time", "it ends before it starts"))?,
        ),
        _ => return Err(cells.problem("time", "one end of it is missing")),
    };
    Ok(SavedTimelineView {
        sources,
        time,
        severity: cells.optional_named("severities", severities_named)?,
        text: cells.value("text")?,
        at: cells.instant("at")?,
    })
}
