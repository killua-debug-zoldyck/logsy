use std::error::Error;
use std::fmt;

use logsy_platform::{RecentFilesError, SettingsError};

/// What could not be stored when the window closed. Each part was tried,
/// whatever happened to the other.
#[derive(Debug)]
pub struct NotStored {
    /// Why the list of recent files was not stored, if it was not.
    pub recent_files: Option<Box<RecentFilesError>>,
    /// Why the preferences were not saved, if they were not.
    pub settings: Option<Box<SettingsError>>,
}

impl NotStored {
    /// `Ok` if both were stored.
    pub(super) fn check(
        recent_files: Option<Box<RecentFilesError>>,
        settings: Option<Box<SettingsError>>,
    ) -> Result<(), Self> {
        if recent_files.is_none() && settings.is_none() {
            return Ok(());
        }
        Err(Self {
            recent_files,
            settings,
        })
    }
}

impl fmt::Display for NotStored {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match (&self.recent_files, &self.settings) {
            (Some(recent), Some(settings)) => write!(formatter, "{recent}; {settings}"),
            (Some(recent), None) => recent.fmt(formatter),
            (None, Some(settings)) => settings.fmt(formatter),
            (None, None) => formatter.write_str("everything was stored"),
        }
    }
}

impl Error for NotStored {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match (&self.recent_files, &self.settings) {
            (Some(recent), _) => Some(recent.as_ref()),
            (None, Some(settings)) => Some(settings.as_ref()),
            (None, None) => None,
        }
    }
}
