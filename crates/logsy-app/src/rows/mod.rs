//! The rows of raw text that a view shows, without drawing.
//!
//! A source can have billions of lines, so only the rows in and near the
//! window are read, by a task: [`RowView`] says what to read next,
//! [`read_rows`] reads it, and [`RowView::accept`] takes it over. It works
//! before the line index has reached the place, because rows are found from
//! their bytes.
//!
//! Every row has the same height: one physical line, not wrapped.

mod display_text;
mod read_rows;
mod row;
mod row_cache;
mod row_limits;
mod row_request;
mod row_text;
mod row_view;
#[cfg(test)]
mod row_view_tests;

pub use display_text::{DisplayKind, DisplayRun, DisplayText, TAB_COLUMNS};
pub use read_rows::read_rows;
pub use row::{Row, RowEnd};
pub use row_limits::{
    DEFAULT_ROW_CACHE_BYTES, DEFAULT_ROW_CACHE_ROWS, DEFAULT_ROW_TEXT_BYTES, MAX_ROW_CACHE_BYTES,
    MAX_ROW_CACHE_ROWS, MAX_ROW_TEXT_BYTES, RowLimits, RowLimitsError,
};
pub use row_request::{JumpTo, RowAnswer, RowRequest, RowTarget, RowTop};
pub use row_view::{RowSlot, RowView};
