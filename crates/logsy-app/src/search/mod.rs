//! Searching the file that is shown, without drawing.
//!
//! [`Workbench::search`](crate::Workbench::search) starts a task that reads the
//! whole file and puts what it finds where the window can see it at once. The
//! [`ActiveSearch`] is everything that is known of the search: its matches, the
//! one the user is at, the text of those that a list shows, and what to mark
//! in the rows of the log.

mod active_search;
mod findings;
mod match_steps;
mod result_text;
mod run_search;
mod search_input;
mod search_limits;

pub(crate) use active_search::WaitsFrom;
pub use active_search::{ActiveSearch, SearchStage, SearchTotals};
pub(crate) use findings::Findings;
pub(crate) use match_steps::StepFrom;
pub use match_steps::{Step, StepNotice};
pub use result_text::ResultText;
pub(crate) use result_text::read_result_text;
pub(crate) use run_search::SearchJob;
pub use search_input::SearchInput;
pub use search_limits::{
    DEFAULT_RESULT_TEXT_BYTES, InvalidResultTextLimit, MAX_RESULT_TEXT_BYTES,
    MIN_RESULT_TEXT_BYTES, ResultTextLimit, SearchLimits,
};
