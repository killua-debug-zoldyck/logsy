use std::path::{Path, PathBuf};

use crate::state_file::{ReadTextError, ReplaceError, read_text, replace_text};
use crate::{Settings, SettingsError, SettingsProblem};

/// Largest settings file that is read, in bytes: far above any the schema
/// can describe, while bounding what a damaged file can make Logsy load.
pub const MAX_SETTINGS_LEN: usize = 64 * 1024;

/// What [`load_settings`] found.
#[derive(Debug)]
pub struct LoadedSettings {
    /// The preferences to use: the file's, or the defaults.
    pub settings: Settings,
    /// Where they came from, to tell the user when it is not their file.
    pub origin: SettingsOrigin,
}

/// Where loaded settings came from.
#[derive(Debug)]
pub enum SettingsOrigin {
    /// The settings file.
    File,
    /// There is no settings file yet; the defaults apply.
    Missing,
    /// The file exists but cannot be used, for the reason given; the
    /// defaults apply and the file is left as it is.
    Unusable(SettingsError),
}

/// What [`save_settings`] did besides saving.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SavedSettings {
    /// Where the unusable file that was there before is kept, if there was
    /// one.
    pub kept_aside: Option<PathBuf>,
}

/// Loads the preferences at `path`. It never fails: without a usable file
/// the defaults apply and [`LoadedSettings::origin`] says why. Nothing is
/// written.
pub fn load_settings(path: &Path) -> LoadedSettings {
    let (settings, origin) = match read_settings(path) {
        Ok(Some(settings)) => (settings, SettingsOrigin::File),
        Ok(None) => (Settings::default(), SettingsOrigin::Missing),
        Err(error) => (Settings::default(), SettingsOrigin::Unusable(error)),
    };
    LoadedSettings { settings, origin }
}

/// Saves `settings` to `path`, creating its folder if needed.
///
/// The text is written to a new file beside `path`, synced to disk and
/// renamed over it, so `path` always holds either the old settings or the
/// new ones, whole. Comments a user wrote in the file are not kept.
///
/// A file there that is not usable settings (damaged, or written by a newer
/// Logsy) is never lost: it is first copied to a new file
/// `<name>.corrupt-<n>` beside it, reported in
/// [`SavedSettings::kept_aside`].
///
/// # Errors
///
/// Returns a [`SettingsError`], leaving the file at `path` as it was, if a
/// preference is outside its range (checked before anything is touched), the
/// old file cannot be read or kept aside, or the new one cannot be written.
pub fn save_settings(path: &Path, settings: &Settings) -> Result<SavedSettings, SettingsError> {
    let text = settings
        .to_text()
        .map_err(|problem| SettingsError::Rejected {
            path: path.to_owned(),
            problem,
        })?;
    let unusable = match read_settings(path) {
        Ok(_) => false,
        Err(SettingsError::Content { .. }) => true,
        // It may be fine: do not replace what could not be looked at.
        Err(other) => return Err(other),
    };
    let path = path.to_owned();
    match replace_text(&path, &text, unusable) {
        Ok(kept_aside) => Ok(SavedSettings { kept_aside }),
        Err(ReplaceError::KeepAside(source)) => Err(SettingsError::KeepAside { path, source }),
        Err(ReplaceError::Write(source)) => Err(SettingsError::Write { path, source }),
    }
}

/// The usable settings at `path`, or `None` if there is no file.
fn read_settings(path: &Path) -> Result<Option<Settings>, SettingsError> {
    let content = |problem| SettingsError::Content {
        path: path.to_owned(),
        problem,
    };
    match read_text(path, MAX_SETTINGS_LEN) {
        Ok(Some(text)) => Settings::parse(&text).map(Some).map_err(content),
        Ok(None) => Ok(None),
        Err(ReadTextError::NotUtf8) => Err(content(SettingsProblem::NotUtf8)),
        Err(ReadTextError::Io(source)) => Err(SettingsError::Read {
            path: path.to_owned(),
            source,
        }),
    }
}
