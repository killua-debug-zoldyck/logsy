use std::path::Path;

use logsy_io::PathReach;

use super::saved_bookmark::check_bookmarks;
use crate::{
    MAX_DOCUMENT_LEN, MAX_SAVED_BOOKMARKS, MAX_SEARCH_PROFILE_LEN, SavedInvestigation, SavedSource,
    SavedSourceView, SavedTab, SavedTimelineView,
};

/// Most sources in a saved investigation: as many as one folder opens by
/// default.
pub const MAX_SAVED_SOURCES: usize = 10_000;

/// Most tabs in a saved investigation.
pub const MAX_SAVED_TABS: usize = 1_000;

/// Longest path, in bytes: 32,767 characters, the longest Windows has, at
/// three bytes each, rounded up.
pub const MAX_SAVED_PATH_LEN: usize = 100_000;

/// Longest label or time zone name, in bytes.
pub const MAX_SAVED_LABEL_LEN: usize = 1_024;

/// Most text in a saved investigation altogether, 64 MiB, so that many long
/// texts cannot fill the memory either.
pub const MAX_SAVED_TEXT_LEN: usize = 64 * 1024 * 1024;

/// What is wrong with part of an investigation. The same checks run before
/// saving and after reading, so whatever is saved can be read back.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct StateProblem {
    /// Which part, such as `sources[2].path`.
    pub(crate) at: String,
    pub(crate) reason: String,
}

impl StateProblem {
    pub(crate) fn new(at: impl Into<String>, reason: impl Into<String>) -> Self {
        Self {
            at: at.into(),
            reason: reason.into(),
        }
    }

    pub(crate) fn too_many(at: impl Into<String>, count: u64, max: usize) -> Self {
        Self::new(
            at,
            format!("there are {count}, and at most {max} are allowed"),
        )
    }

    pub(crate) fn too_long(at: impl Into<String>, len: u64, max: usize) -> Self {
        Self::new(
            at,
            format!("it has {len} bytes, and at most {max} are allowed"),
        )
    }
}

pub(super) type Checked = Result<(), StateProblem>;

impl SavedInvestigation {
    /// Checks everything that is not checked when a value is made.
    pub(crate) fn check(&self) -> Checked {
        at_most("sources", self.sources.len(), MAX_SAVED_SOURCES)?;
        at_most("tabs", self.tabs.len(), MAX_SAVED_TABS)?;
        at_most("bookmarks", self.bookmarks.len(), MAX_SAVED_BOOKMARKS)?;
        let mut text = 0;
        for (index, source) in self.sources.iter().enumerate() {
            text += check_source(&format!("sources[{index}]"), source)?;
        }
        for (index, tab) in self.tabs.iter().enumerate() {
            text += check_tab(&format!("tabs[{index}]"), tab, self.sources.len())?;
        }
        text += check_bookmarks(&self.bookmarks, self.sources.len())?;
        short("the investigation", text, MAX_SAVED_TEXT_LEN)?;
        if self
            .active_tab
            .is_some_and(|active| active >= self.tabs.len())
        {
            return Err(StateProblem::new("active_tab", "there is no such tab"));
        }
        Ok(())
    }
}

/// Checks `source` and returns the length of its texts.
fn check_source(at: &str, source: &SavedSource) -> Result<usize, StateProblem> {
    let path = check_path(&format!("{at}.path"), &source.path)?;
    short(
        &format!("{at}.label"),
        source.label.len(),
        MAX_SAVED_LABEL_LEN,
    )?;
    let zone = source.time_zone.as_ref().map_or(0, String::len);
    short(&format!("{at}.time_zone"), zone, MAX_SAVED_LABEL_LEN)?;
    let profile = source.profile.as_ref().map_or(0, String::len);
    short(&format!("{at}.profile"), profile, MAX_DOCUMENT_LEN)?;
    if let Some(evidence) = &source.evidence {
        fits(&format!("{at}.length"), evidence.identity.snapshot.len)?;
        fits(&format!("{at}.tail_end"), evidence.tail.span.end().get())?;
    }
    Ok(path + source.label.len() + zone + profile)
}

fn check_path(at: &str, path: &Path) -> Result<usize, StateProblem> {
    let Some(text) = path.to_str() else {
        return Err(StateProblem::new(
            at,
            "the path is not valid Unicode and cannot be stored exactly: rename the file",
        ));
    };
    short(at, text.len(), MAX_SAVED_PATH_LEN)?;
    if PathReach::of(path) == PathReach::Relative || text.contains('\0') {
        return Err(StateProblem::new(at, "it is not the full path of a file"));
    }
    Ok(text.len())
}

/// Checks `tab` and returns the length of its texts.
fn check_tab(at: &str, tab: &SavedTab, sources: usize) -> Result<usize, StateProblem> {
    match tab {
        SavedTab::Source { source, view } => {
            if *source >= sources {
                return Err(StateProblem::new(
                    format!("{at}.source"),
                    "it is not a source of the investigation",
                ));
            }
            check_source_view(at, view)?;
            Ok(0)
        }
        SavedTab::Timeline(view) => check_timeline_view(at, view, sources),
    }
}

fn check_source_view(at: &str, view: &SavedSourceView) -> Checked {
    if let Some(selection) = view.selection {
        fits(&format!("{at}.selection_anchor"), selection.anchor.get())?;
        fits(&format!("{at}.selection_active"), selection.active.get())?;
    }
    let Some(paused) = view.paused else {
        return Ok(());
    };
    fits(&format!("{at}.lines_before"), paused.lines_before)?;
    if let Some(anchor) = paused.anchor {
        fits(&format!("{at}.anchor_line"), anchor.line)?;
        fits(&format!("{at}.anchor_offset"), anchor.offset.get())?;
    }
    let no_line = paused.anchor.is_some_and(|anchor| anchor.line == 0);
    if no_line {
        return Err(StateProblem::new(
            format!("{at}.anchor_line"),
            "line numbers start at 1",
        ));
    }
    if paused.anchor.is_none() && paused.stale.is_some() {
        return Err(StateProblem::new(
            format!("{at}.anchor_stale"),
            "there is no anchor that could be stale",
        ));
    }
    Ok(())
}

fn check_timeline_view(
    at: &str,
    view: &SavedTimelineView,
    sources: usize,
) -> Result<usize, StateProblem> {
    if let Some(shown) = &view.sources {
        let ascending = shown.is_sorted_by(|a, b| a < b);
        if !ascending || shown.last().is_some_and(|last| *last >= sources) {
            return Err(StateProblem::new(
                format!("{at}.sources"),
                "they must be sources of the investigation, each once, in ascending order",
            ));
        }
    }
    let text = view.text.as_ref().map_or(0, String::len);
    short(&format!("{at}.text"), text, MAX_SEARCH_PROFILE_LEN)?;
    Ok(text)
}

/// SQLite's integers have a sign. No file and no line count is this large.
pub(super) fn fits(at: &str, value: u64) -> Checked {
    if i64::try_from(value).is_err() {
        return Err(StateProblem::new(at, "it is too large a number"));
    }
    Ok(())
}

fn at_most(at: &str, count: usize, max: usize) -> Checked {
    if count > max {
        return Err(StateProblem::too_many(at, count as u64, max));
    }
    Ok(())
}

pub(super) fn short(at: &str, len: usize, max: usize) -> Checked {
    if len > max {
        return Err(StateProblem::too_long(at, len as u64, max));
    }
    Ok(())
}
