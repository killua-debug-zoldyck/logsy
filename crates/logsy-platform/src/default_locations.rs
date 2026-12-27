use std::path::{Path, PathBuf};

/// The settings file of the signed-in Windows user:
/// `%APPDATA%\Logsy\settings.toml`.
///
/// `None` if the `APPDATA` environment variable is not set to an absolute
/// path; the caller then has to ask for a path rather than guess one.
pub fn default_settings_path() -> Option<PathBuf> {
    in_user_folder("APPDATA", "settings.toml")
}

/// The recent-files list of the signed-in Windows user:
/// `%LOCALAPPDATA%\Logsy\recent.toml`. It is in the local folder because its
/// paths are of this computer, and Windows may copy the other one to the
/// user's other computers.
///
/// `None` as for [`default_settings_path`]; the list then lives in memory
/// only.
pub fn default_recent_files_path() -> Option<PathBuf> {
    in_user_folder("LOCALAPPDATA", "recent.toml")
}

fn in_user_folder(variable: &str, name: &str) -> Option<PathBuf> {
    std::env::var_os(variable).and_then(|folder| path_in(Path::new(&folder), name))
}

fn path_in(folder: &Path, name: &str) -> Option<PathBuf> {
    folder
        .is_absolute()
        .then(|| folder.join("Logsy").join(name))
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::path_in;

    #[test]
    fn only_an_absolute_folder_is_used() {
        assert_eq!(
            path_in(Path::new(r"C:\Data"), "settings.toml").as_deref(),
            Some(Path::new(r"C:\Data\Logsy\settings.toml"))
        );
        assert_eq!(path_in(Path::new(""), "settings.toml"), None);
        assert_eq!(path_in(Path::new(r"Data\Roaming"), "settings.toml"), None);
    }
}
