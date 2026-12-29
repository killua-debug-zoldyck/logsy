//! Windows integration for Logsy.
//!
//! All Windows-specific code lives in this crate, so engine crates stay
//! portable and testable (engineering standards §6). It currently provides
//! [`SourceFile`], the read-only handle through which every source is read,
//! opened so that it never prevents the log's writer from appending,
//! rotating or deleting the file, [`OpenFailure`], which classifies why
//! a source could not be opened, [`check_path_identity`], which tells
//! whether a path still names an open file (by [`FileId`] where reliable,
//! otherwise by sizes and timestamps, flagged degraded), and [`walk_directory`], which lists the files
//! of a folder to open or search, by [`FileMask`], without following
//! symbolic links or junctions.
//!
//! [`DirectoryWatcher`] reports changes in a folder as hints for
//! `logsy_io::SourceMonitor`.
//!
//! [`Settings`] are the user's preferences in `settings.toml`:
//! [`load_settings`] falls back to the defaults with a reason, and
//! [`save_settings`] replaces the file atomically and keeps a damaged one
//! aside.
//!
//! [`RecentFiles`] is the list of files opened last, kept in its own
//! file the same way ([`load_recent_files`], [`save_recent_files`]), and
//! [`FileIdentity`] is what is remembered of a closed file to recognise it.
//!
//! [`PathReach`] tells from a path's text whether opening it could contact
//! another computer.
//!
//! [`pick_path`] shows the Windows picker for a file to open, a folder or a
//! new file to save, as a [`PickRequest`] describes it, over the window
//! that owns it.
//!
//! [`open_with_default_app`] shows a local file, such as a page of the user
//! guide, in the program Windows opens it with.
//!
//! [`system_contrast`] tells whether Windows High Contrast is on, and gives
//! the [`ContrastColours`] of its theme.
//!
//! Logsy targets Windows only; the crate does not build elsewhere.
//!
//! # Unsafe code
//!
//! Three modules allow `unsafe`, each for Win32 APIs that the standard
//! library does not expose, called through `windows-sys`: `file_id`
//! (`GetFileInformationByHandleEx`, for 128-bit file IDs and remote-file
//! detection), `directory_watch` (`ReadDirectoryChangesW` and
//! `CancelSynchronousIo`, for file-system notifications) and
//! `system_contrast` (`SystemParametersInfoW` and `GetSysColor`, to read
//! High Contrast, ADR 0023). Every block documents its safety invariant.
//!
//! This crate depends on no UI framework.

#[cfg(not(windows))]
compile_error!("logsy-platform supports Windows only");

mod atomic_file;
mod default_app;
mod default_locations;
mod directory_walk;
mod directory_watch;
mod file_id;
mod file_identity;
mod file_mask;
mod file_picker;
mod file_snapshot;
mod open_failure;
mod path_identity;
mod path_reach;
mod recent_files;
mod recent_files_error;
mod recent_files_file;
mod recent_files_limit;
mod settings;
mod settings_error;
mod settings_file;
mod source_file;
mod state_file;
mod system_contrast;
mod walk_error;
mod walk_options;

pub use default_app::open_with_default_app;
pub use default_locations::{default_recent_files_path, default_settings_path};
pub use directory_walk::{
    SkipReason, SkippedEntry, WalkListing, walk_directory, walk_directory_reporting,
};
pub use directory_watch::{DirectoryChange, DirectoryWatcher};
pub use file_id::FileId;
pub use file_identity::FileIdentity;
pub use file_mask::FileMask;
pub use file_picker::{PickKind, PickRequest, pick_path, start_folder};
pub use file_snapshot::FileSnapshot;
pub use open_failure::OpenFailure;
pub use path_identity::{IdentityCheck, IdentityQuality, PathIdentity, check_path_identity};
pub use path_reach::PathReach;
pub use recent_files::{RECENT_FILES_SCHEMA_VERSION, RecentFiles};
pub use recent_files_error::{RecentFilesError, RecentFilesProblem};
pub use recent_files_file::{
    LoadedRecentFiles, MAX_RECENT_FILE_LEN, RecentFilesOrigin, SavedRecentFiles, load_recent_files,
    save_recent_files,
};
pub use recent_files_limit::{
    DEFAULT_MAX_RECENT_FILES, MAX_RECENT_FILES_CEILING, RecentFilesLimit,
};
pub use settings::{MAX_BOOKMARKS_CEILING, MAX_FONT_NAME_CHARS, SETTINGS_SCHEMA_VERSION, Settings};
pub use settings_error::{SettingsError, SettingsProblem};
pub use settings_file::{
    LoadedSettings, MAX_SETTINGS_LEN, SavedSettings, SettingsOrigin, load_settings, save_settings,
};
pub use source_file::SourceFile;
pub use system_contrast::{ContrastColours, SystemColour, system_contrast};
pub use walk_error::WalkError;
pub use walk_options::{DEFAULT_MAX_WALK_FILES, MAX_WALK_FILES, WalkOptions};
