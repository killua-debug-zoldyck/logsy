//! The rows of a log on screen.

pub(in crate::ui) mod highlight_look;
pub(in crate::ui) mod level_look;
mod log_area;
mod log_keys;
mod row_layout;
mod row_marks_in_view;
mod row_painter;
mod row_places;
mod scroll_input;
mod select_keys;
mod select_mouse;
mod spoken_log;
mod view_columns;
mod wrap_fit;

pub use log_area::{LogAsked, LogView};
pub use log_keys::{LOG_KEYS, LogKey};
