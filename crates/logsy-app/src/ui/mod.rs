//! The desktop window, on egui and eframe with glow (ADR 0001).
//!
//! Only this module and what is below it use the UI toolkit. Its code draws
//! state and turns input into commands; the state itself is in the other
//! modules of this crate, without any type of the toolkit, so that it can be
//! tested without a window.
//!
//! - [`run`] starts the program.
//! - [`Palette`], [`sizes`] and [`apply_tokens`] are the design tokens: the
//!   only place with colours and sizes.
//! - [`FrameLoop`] draws a frame only when something changed.
//! - [`load_fonts`] takes the fonts from Windows. Logsy ships none.
//! - [`ReaderSettings`] are the user's log font, its size, the line spacing
//!   and wrapping, set in the Reader settings dialog.

mod app_icon;
mod bookmark_list;
mod bookmark_messages;
mod buttons;
mod chart;
mod check_marks;
mod choice_row;
mod closing;
mod command_line;
mod commands;
mod contrast_follower;
#[cfg(test)]
mod count_cancel_tests;
mod cut_text;
mod dialog;
mod drop_text;
mod entered;
mod evidence_dialog;
mod evidence_text;
mod focus_mark;
mod folder_dialog;
#[cfg(test)]
mod folder_progress_tests;
mod fonts;
mod form;
mod frame_loop;
mod frequency;
mod go_to_dialog;
mod highlight_dialog;
mod highlight_rule_row;
mod icons;
mod keys_dialog;
mod lay_out_text;
mod list_panel;
mod list_tabs;
mod lists;
mod live_bar;
mod log_view;
mod logsy_window;
mod main_view;
mod menu_bar;
#[cfg(test)]
mod menu_bar_tests;
mod metrics;
mod moment_list;
mod note_editor;
mod notices;
mod number_text;
mod open_path_dialog;
mod path_field;
mod picker;
mod preview;
mod reader_dialog;
mod reader_settings;
mod reading_mark;
mod recent_files_list;
mod records_list;
mod records_text;
mod redaction_preview_view;
mod redaction_rule_row;
mod renderer_strings;
mod result_list;
mod row_list;
mod scroll_bar;
mod scrolled_bars;
mod scrolled_lines;
mod search_bar;
mod search_switches;
mod search_text;
mod setup_drawer;
mod shortcuts;
mod skipped_list;
mod source_boxes;
mod source_reading_dialog;
mod source_reading_row;
mod source_reading_text;
mod sources_sidebar;
mod start;
mod start_error;
mod status_bar;
mod tab_bar;
mod timeline;
mod tokens;
mod wheel;
mod workspace_paths;

pub use crate::command::Action;
pub use command_line::{CommandLine, USAGE, UsageError};
pub use commands::{COMMANDS, Command, Keys, Menu, shortcuts};
pub use fonts::{
    FontError, LoadedFonts, bold_log_family, heading_family, installed_log_fonts, load_fonts,
    windows_font_folder,
};
pub use frame_loop::FrameLoop;
pub use log_view::{LOG_KEYS, LogAsked, LogKey, LogView};
pub use logsy_window::LogsyWindow;
pub use main_view::{MainView, NotStored};
pub use picker::{answer_pick, take_pick};
pub use reader_settings::ReaderSettings;
pub use start::{WindowOptions, run, run_with};
pub use start_error::StartError;
pub use tokens::{
    FillInk, FillMark, FillPattern, HighlightTints, LEVEL_FILLS, LevelFills, NEUTRAL_VIOLET,
    Palette, apply_tokens, fit_spacing, sizes,
};
