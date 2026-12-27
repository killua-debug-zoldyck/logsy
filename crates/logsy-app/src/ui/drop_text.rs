//! What the window says while files are dragged over it: the names of what
//! will open. Only the names that the drag carries are used; nothing is
//! looked at before the drop.

use std::path::Path;

use crate::DisplayText;

/// The most names said; the others are counted.
const NAMED: usize = 3;

/// Columns of a name that are said.
const NAME_COLUMNS: usize = 200;

/// "Drop to open a.log, b.log and 2 more", for the paths dragged over the
/// window. A drag that names no path says what a drop does.
pub(super) fn drop_title<'a>(paths: impl Iterator<Item = &'a Path>) -> String {
    let names: Vec<String> = paths.map(name_of).collect();
    let Some((last, first)) = names.split_last() else {
        return "Drop to open".to_owned();
    };
    let said = match first.len() {
        0 => last.clone(),
        more if more < NAMED => format!("{} and {last}", first.join(", ")),
        _ => {
            let others = names.len() - NAMED;
            format!("{} and {others} more", names[..NAMED].join(", "))
        }
    };
    format!("Drop to open {said}")
}

/// What dropping does with what is named.
pub(super) const DROP_TEXT: &str =
    "Each file opens in its own tab, and a folder opens the files in it.";

fn name_of(path: &Path) -> String {
    let name = path.file_name().unwrap_or(path.as_os_str());
    let name = name.to_string_lossy();
    DisplayText::new(&name, 0, NAME_COLUMNS).text().to_owned()
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;

    fn title(names: &[&str]) -> String {
        let paths: Vec<PathBuf> = names
            .iter()
            .map(|name| Path::new(r"C:\x").join(name))
            .collect();
        drop_title(paths.iter().map(PathBuf::as_path))
    }

    #[test]
    fn up_to_three_names_are_said_and_the_rest_counted() {
        assert_eq!(title(&[]), "Drop to open");
        assert_eq!(title(&["a.log"]), "Drop to open a.log");
        assert_eq!(title(&["a.log", "logs"]), "Drop to open a.log and logs");
        assert_eq!(title(&["a", "b", "c"]), "Drop to open a, b and c",);
        assert_eq!(
            title(&["a", "b", "c", "d", "e"]),
            "Drop to open a, b, c and 2 more",
        );
    }

    #[test]
    fn a_name_cannot_hide_characters() {
        let said = title(&["a\u{202e}gol.exe"]);
        assert!(!said.contains('\u{202e}'), "{said}");
    }
}
