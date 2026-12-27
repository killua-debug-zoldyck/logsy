use std::collections::HashMap;
use std::path::Path;

use logsy_parser::{TimeRange, UtcTimestamp};
use rusqlite::{Transaction, TransactionBehavior, params};

use super::bookmark_rows::save_bookmark;
use super::stored_evidence::save_evidence;
use super::stored_names::{SOURCE_TAB, TIMELINE_TAB, encoding_name, reset_name, severities_text};
use crate::{
    SavedInvestigation, SavedSource, SavedSourceView, SavedTab, SavedTimelineView, Workspace,
    WorkspaceError,
};

// Counts, places and offsets are cast to SQLite's signed integers below.
// `SavedInvestigation::check` has made sure that they fit.

/// The tables of the investigation, each after the ones that refer to it.
const CLEAR: &str =
    "DELETE FROM bookmarks; DELETE FROM timeline_sources; DELETE FROM timeline_views;
                     DELETE FROM source_views; DELETE FROM tabs;
                     DELETE FROM source_evidence; DELETE FROM sources;
                     DELETE FROM source_profiles;";

/// The saved investigation.
impl Workspace {
    /// Replaces the saved investigation with `investigation`, in one
    /// transaction: after a crash the workspace holds the old one or the new
    /// one. Saved documents are not touched.
    ///
    /// # Errors
    ///
    /// Returns [`WorkspaceError::InvalidState`], naming the part, for a state
    /// that could not be read back: a path that is not a full path in valid
    /// Unicode, a reference to a source that is not there, or more or longer
    /// entries than allowed. It is checked before anything is written. Also
    /// returns the errors of writing the workspace.
    pub fn save_investigation(
        &mut self,
        investigation: &SavedInvestigation,
    ) -> Result<(), WorkspaceError> {
        self.save_with_confirmation(investigation, true).map(|_| ())
    }

    /// Create and populate a new file after checking the complete snapshot.
    ///
    /// # Errors
    ///
    /// Returns the validation, creation or initial write error. A failed
    /// initial write cleans up only a file created by this call.
    pub fn create_investigation(
        path: &Path,
        investigation: &SavedInvestigation,
    ) -> Result<(), WorkspaceError> {
        validate(investigation)?;
        Self::create_initialized(path, |workspace| {
            replace(&mut workspace.connection, investigation, true)
                .map(|_| ())
                .map_err(|error| WorkspaceError::from_database(path, error))
        })
        .map(|_| ())
    }

    /// Save unless an empty source list would replace existing sources
    /// without consent. Returns false when confirmation is needed.
    ///
    /// # Errors
    ///
    /// Returns the same errors as [`Self::save_investigation`].
    pub fn save_with_confirmation(
        &mut self,
        investigation: &SavedInvestigation,
        allow_empty: bool,
    ) -> Result<bool, WorkspaceError> {
        validate(investigation)?;
        replace(&mut self.connection, investigation, allow_empty)
            .map_err(|error| WorkspaceError::from_database(&self.path, error))
    }
}

fn validate(investigation: &SavedInvestigation) -> Result<(), WorkspaceError> {
    investigation
        .check()
        .map_err(|problem| WorkspaceError::InvalidState {
            at: problem.at,
            reason: problem.reason,
        })
}

fn replace(
    connection: &mut rusqlite::Connection,
    investigation: &SavedInvestigation,
    allow_empty: bool,
) -> rusqlite::Result<bool> {
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    if !allow_empty
        && investigation.sources.is_empty()
        && transaction.query_row("SELECT EXISTS(SELECT 1 FROM sources)", [], |row| {
            row.get::<_, bool>(0)
        })?
    {
        return Ok(false);
    }
    transaction.execute_batch(CLEAR)?;
    let mut profiles = HashMap::new();
    for (id, source) in (0_i64..).zip(&investigation.sources) {
        save_source(&transaction, id, source, &mut profiles)?;
    }
    let active_tab = investigation.active_tab.map(|active| active as i64);
    for (position, tab) in (0_i64..).zip(&investigation.tabs) {
        let active = active_tab == Some(position);
        save_tab(&transaction, position, tab, active)?;
    }
    for (id, bookmark) in (0_i64..).zip(&investigation.bookmarks) {
        save_bookmark(&transaction, id, bookmark)?;
    }
    transaction.commit()?;
    Ok(true)
}

/// Writes `source`; `profiles` are the texts written so far, with their ids.
fn save_source<'a>(
    transaction: &Transaction<'_>,
    id: i64,
    source: &'a SavedSource,
    profiles: &mut HashMap<&'a str, i64>,
) -> rusqlite::Result<()> {
    let profile = match source.profile.as_deref() {
        None => None,
        Some(text) => Some(match profiles.get(text) {
            Some(known) => *known,
            None => {
                transaction.execute("INSERT INTO source_profiles (text) VALUES (?1)", [text])?;
                let new = transaction.last_insert_rowid();
                profiles.insert(text, new);
                new
            }
        }),
    };
    transaction.execute(
        "INSERT INTO sources (id, path, label, encoding, profile, time_zone, reference_year,
                                  generation)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        params![
            id,
            // Checked to be valid Unicode.
            source.path.to_string_lossy(),
            source.label,
            encoding_name(source.encoding),
            profile,
            source.time_zone,
            source.reference_year,
            source.generation.get(),
        ],
    )?;
    match &source.evidence {
        Some(evidence) => save_evidence(transaction, id, evidence),
        None => Ok(()),
    }
}

fn save_tab(
    transaction: &Transaction<'_>,
    position: i64,
    tab: &SavedTab,
    active: bool,
) -> rusqlite::Result<()> {
    let (kind, source) = match tab {
        SavedTab::Source { source, .. } => (SOURCE_TAB, Some(*source as i64)),
        SavedTab::Timeline(_) => (TIMELINE_TAB, None),
    };
    transaction.execute(
        "INSERT INTO tabs (position, kind, source, active) VALUES (?1, ?2, ?3, ?4)",
        params![position, kind, source, active],
    )?;
    match tab {
        SavedTab::Source { view, .. } => save_source_view(transaction, position, view),
        SavedTab::Timeline(view) => save_timeline_view(transaction, position, view),
    }
}

fn save_source_view(
    transaction: &Transaction<'_>,
    tab: i64,
    view: &SavedSourceView,
) -> rusqlite::Result<()> {
    let anchor = view.paused.and_then(|paused| paused.anchor);
    let stale = view.paused.and_then(|paused| paused.stale);
    transaction
        .execute(
            "INSERT INTO source_views (tab, paused, lines_before, anchor_generation, anchor_line,
                                       anchor_offset, anchor_stale, selection_generation,
                                       selection_anchor, selection_active)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
            params![
                tab,
                view.paused.is_some(),
                view.paused.map(|paused| paused.lines_before.cast_signed()),
                anchor.map(|anchor| anchor.generation.get()),
                anchor.map(|anchor| anchor.line.cast_signed()),
                anchor.map(|anchor| anchor.offset.get().cast_signed()),
                stale.map(reset_name),
                view.selection.map(|selection| selection.generation.get()),
                view.selection
                    .map(|selection| selection.anchor.get().cast_signed()),
                view.selection
                    .map(|selection| selection.active.get().cast_signed()),
            ],
        )
        .map(|_| ())
}

fn save_timeline_view(
    transaction: &Transaction<'_>,
    tab: i64,
    view: &SavedTimelineView,
) -> rusqlite::Result<()> {
    let (from, until) = (
        view.time.map(TimeRange::start),
        view.time.map(TimeRange::end),
    );
    transaction.execute(
        "INSERT INTO timeline_views (tab, all_sources, from_seconds, from_nanos,
                                         until_seconds, until_nanos, severities, text,
                                         at_seconds, at_nanos)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
        params![
            tab,
            view.sources.is_none(),
            from.map(UtcTimestamp::unix_seconds),
            from.map(UtcTimestamp::subsec_nanos),
            until.map(UtcTimestamp::unix_seconds),
            until.map(UtcTimestamp::subsec_nanos),
            view.severity.map(severities_text),
            view.text,
            view.at.map(UtcTimestamp::unix_seconds),
            view.at.map(UtcTimestamp::subsec_nanos),
        ],
    )?;
    for source in view.sources.iter().flatten() {
        transaction.execute(
            "INSERT INTO timeline_sources (tab, source) VALUES (?1, ?2)",
            [tab, *source as i64],
        )?;
    }
    Ok(())
}
