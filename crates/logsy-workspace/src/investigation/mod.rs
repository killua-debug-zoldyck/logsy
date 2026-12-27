//! The saved investigation: sources, tabs, filters and view state, and
//! bookmarks with their notes.

mod bookmark_rows;
mod cells;
mod load_investigation;
mod save_investigation;
mod saved_bookmark;
mod saved_state;
mod size_check;
mod state_check;
mod stored_evidence;
mod stored_names;

pub use saved_bookmark::{MAX_ANNOTATION_LEN, MAX_SAVED_BOOKMARKS, SavedBookmark, SavedMark};
pub use saved_state::{
    SavedInvestigation, SavedPause, SavedPosition, SavedSelection, SavedSource, SavedSourceView,
    SavedTab, SavedTimelineView,
};
pub use state_check::{
    MAX_SAVED_LABEL_LEN, MAX_SAVED_PATH_LEN, MAX_SAVED_SOURCES, MAX_SAVED_TABS, MAX_SAVED_TEXT_LEN,
};
