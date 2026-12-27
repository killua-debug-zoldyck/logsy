use std::ffi::OsString;
use std::path::PathBuf;

use super::FontError;

/// The folder with the fonts of Windows, from an environment such as
/// `std::env::var_os`. Windows need not be in `C:\Windows`.
///
/// # Errors
///
/// Returns [`FontError::NoWindowsFolder`] if no variable holds a full path.
pub fn windows_font_folder(
    environment: impl Fn(&str) -> Option<OsString>,
) -> Result<PathBuf, FontError> {
    ["WINDIR", "SystemRoot"]
        .iter()
        .filter_map(|name| environment(name))
        .map(PathBuf::from)
        .find(|folder| folder.is_absolute())
        .map(|folder| folder.join("Fonts"))
        .ok_or(FontError::NoWindowsFolder)
}
