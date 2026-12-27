//! Sources opened before: in this session, and the recent files.

mod check_recent_files;
mod history_error;
mod history_limit;
mod open_known;
mod recent_list;
mod reopen_source;
mod session_history;

pub use check_recent_files::{CheckOutcome, RecentFileStatus, check_recent_files};
pub use history_error::HistoryError;
pub use history_limit::{DEFAULT_MAX_HISTORY_ENTRIES, HistoryLimit, MAX_HISTORY_ENTRIES_CEILING};
pub(crate) use open_known::{KnownFile, open_known};
pub use recent_list::{RecentCheck, RecentList, RecentRow};
pub use reopen_source::{ReopenOutcome, ReopenedSource, reopen_source};
pub use session_history::{HistoryEntry, SessionHistory, SourceState};
