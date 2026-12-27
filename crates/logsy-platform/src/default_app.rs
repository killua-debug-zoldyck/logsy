//! Showing a local file in the program Windows opens it with, such as a page
//! of the user guide in the default browser.

use std::io;
use std::path::Path;
use std::process::Command;

/// Opens the file at `path` in the program that Windows associates with it,
/// through File Explorer, and returns once that has started.
///
/// Only a file that exists is handed over, so that Explorer never searches
/// for a name or opens a folder in its place. `path` is passed as one
/// argument, never through a shell.
///
/// # Errors
///
/// [`io::ErrorKind::NotFound`] if there is no file at `path`, or the error of
/// starting Explorer.
pub fn open_with_default_app(path: &Path) -> io::Result<()> {
    if !path.is_file() {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            format!("there is no file at {}", path.display()),
        ));
    }
    // Explorer hands the file on and ends; its exit code says nothing about
    // whether the file was shown, so it is not waited for.
    Command::new("explorer.exe").arg(path).spawn().map(drop)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_missing_file_is_refused_without_starting_anything() {
        let missing = std::env::temp_dir().join("logsy-no-such-guide-page.html");
        let error = open_with_default_app(&missing).err();
        assert_eq!(
            error.map(|error| error.kind()),
            Some(io::ErrorKind::NotFound)
        );
    }

    #[test]
    fn a_folder_is_refused() {
        let error = open_with_default_app(&std::env::temp_dir()).err();
        assert_eq!(
            error.map(|error| error.kind()),
            Some(io::ErrorKind::NotFound)
        );
    }
}
