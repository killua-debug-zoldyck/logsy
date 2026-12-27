//! Selecting text of a source and copying it.

mod caret_move;
mod copy_limit;
mod copy_selection;
mod select_lines;
mod selected_range;
mod selection_error;
mod word;

pub use caret_move::{CaretMove, moved_caret};
pub use copy_limit::{CopyLimit, DEFAULT_MAX_COPY_BYTES, MAX_COPY_BYTES_CEILING};
pub use copy_selection::{CopiedText, CopyOutcome, copy_selection};
pub use select_lines::select_lines;
pub use selected_range::Selection;
pub use selection_error::SelectionError;
pub use word::word_at;
