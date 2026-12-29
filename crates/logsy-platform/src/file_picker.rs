//! The Windows pickers for a file to open, a folder, and a new file to save
//! (UI polish D5), through `rfd`, so that no COM code of Logsy's own is
//! needed. A picker is modal to the window that `owner` names: Windows
//! keeps it in front of that window and gives the keyboard back to it when
//! the picker closes.

use std::path::{Path, PathBuf};

use raw_window_handle::{HasDisplayHandle, HasWindowHandle};
use rfd::FileDialog;

/// What a picker asks the user for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PickKind {
    /// A file that exists, to open.
    File,
    /// A folder that exists.
    Folder,
    /// The path of a new file, offered with `extension`, such as "logsy",
    /// which Windows adds if the user types none, under the name of its
    /// kind, such as "Logsy workspace".
    NewFile {
        /// The name of the kind of file, such as "Logsy workspace".
        kind_name: String,
        /// Its extension without the dot, such as "logsy".
        extension: String,
    },
}

/// What a picker shows: its title, and the folder it starts in, if one is
/// known.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PickRequest {
    /// What is picked.
    pub kind: PickKind,
    /// The picker's title, such as "Open a log file".
    pub title: String,
    /// What the user typed before, whose folder the picker starts in.
    pub start: Option<PathBuf>,
}

/// Shows the picker that `request` describes, over `owner`, and waits until
/// the user chooses or cancels. Returns the path chosen, `None` if the user
/// cancelled. Long paths are returned as Windows gives them.
pub fn pick_path<W>(request: &PickRequest, owner: &W) -> Option<PathBuf>
where
    W: HasWindowHandle + HasDisplayHandle + ?Sized,
{
    let mut dialog = FileDialog::new()
        .set_title(request.title.as_str())
        .set_parent(owner);
    if let Some(start) = request.start.as_deref().and_then(start_folder) {
        dialog = dialog.set_directory(start);
    }
    match &request.kind {
        PickKind::File => dialog.pick_file(),
        PickKind::Folder => dialog.pick_folder(),
        PickKind::NewFile {
            kind_name,
            extension,
        } => dialog
            .add_filter(kind_name.as_str(), &[extension.as_str()])
            .save_file(),
    }
}

/// The folder a picker starts in for `typed`, what the user typed before:
/// the folder itself, or the folder of a file; `None` if neither is there,
/// and Windows starts where it last did.
#[must_use]
pub fn start_folder(typed: &Path) -> Option<&Path> {
    if typed.is_dir() {
        return Some(typed);
    }
    typed.parent().filter(|parent| parent.is_dir())
}

#[cfg(test)]
mod tests {
    use super::start_folder;

    #[test]
    fn a_picker_starts_in_the_folder_of_what_was_typed() {
        let folder = std::env::temp_dir();
        assert_eq!(start_folder(&folder), Some(folder.as_path()));
        let file = folder.join("no such file.logsy");
        assert_eq!(start_folder(&file), Some(folder.as_path()));
        let nowhere = folder.join("no such folder").join("x.logsy");
        assert_eq!(start_folder(&nowhere), None);
        assert_eq!(start_folder(std::path::Path::new("")), None);
    }
}
