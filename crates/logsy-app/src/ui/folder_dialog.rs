use std::path::{Path, PathBuf};

use eframe::egui::{Id, TextEdit, Ui};
use logsy_platform::{FileMask, WalkError, WalkOptions};

use super::dialog::{DialogFrame, say_check, show_framed};
use super::entered::is_entered;
use super::focus_mark::{follow_focus, mark_focus};
use super::number_text::{grouped, whole_number};
use super::{Palette, sizes};
use crate::Session;
use crate::ui::buttons::add_primary;
use crate::ui::check_marks::check_box;

/// What stands between two masks. A space or a comma can be part of a name.
const BETWEEN_MASKS: char = ';';

/// Asks for a folder and for which of its files to open. What was entered
/// stays for the next time.
#[derive(Default)]
pub(super) struct FolderDialog {
    is_open: bool,
    folder: String,
    include: String,
    exclude: String,
    with_subfolders: bool,
    /// The most files; empty until the dialog was open once.
    limit: String,
    /// Why nothing was opened, under the field it is about.
    check: Option<Check>,
    takes_focus: bool,
}

/// A field of the dialog.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Field {
    Folder,
    Include,
    Exclude,
    Limit,
}

/// What is wrong, and in which field.
#[derive(Debug)]
struct Check {
    field: Field,
    text: String,
}

impl Check {
    fn new(field: Field, text: impl ToString) -> Self {
        Self {
            field,
            text: text.to_string(),
        }
    }
}

/// What the user chose.
struct Chosen {
    folder: PathBuf,
    options: WalkOptions,
}

impl FolderDialog {
    pub(super) fn open(&mut self, session: &Session) {
        self.is_open = true;
        self.takes_focus = true;
        self.check = None;
        if self.limit.is_empty() {
            self.limit = session.folder_file_limit().to_string();
        }
    }

    /// Draws the dialog, if it is open, and opens the folder. Its tab shows
    /// how far that is.
    pub(super) fn draw(&mut self, ui: &Ui, palette: &Palette, session: &mut Session) {
        if !self.is_open {
            return;
        }
        let frame = DialogFrame {
            title: "Open folder",
            purpose: "Opens the files of a folder, each in its own tab. Nothing is changed.",
            width: sizes::FOLDER_DIALOG,
        };
        let dialog = show_framed(
            ui,
            palette,
            frame,
            |ui| self.draw_fields(ui, palette, session),
            |ui, asked| {
                let open = add_primary(ui, palette, true, "Open files");
                mark_focus(ui, &open, palette);
                let cancel = ui.button("Cancel");
                mark_focus(ui, &cancel, palette);
                asked.cancels = cancel.clicked();
                asked.opens |= open.clicked();
            },
        );
        let Asked { opens, cancels } = dialog.inner;
        if opens {
            let opened = self.chosen().and_then(|chosen| {
                let opened = session.open_folder(&chosen.folder, chosen.options);
                opened.map_err(|error| Check::new(Field::Folder, error))
            });
            match opened {
                Ok(_) => self.is_open = false,
                Err(check) => {
                    self.check = Some(check);
                    self.takes_focus = true;
                }
            }
            ui.ctx().request_repaint();
        }
        if cancels || dialog.should_close() {
            self.is_open = false;
        }
    }

    fn draw_fields(&mut self, ui: &mut Ui, palette: &Palette, session: &Session) -> Asked {
        let mut entered = false;
        let check = self.check.as_ref();
        let mut field = |ui: &mut Ui, which: Field, name: &str, hint: &str, text: &mut String| {
            ui.label(name);
            let field = TextEdit::singleline(text)
                .id(Id::unique(("folder dialog", which as u8)))
                .hint_text(hint)
                .desired_width(f32::INFINITY);
            let response = ui.add(field).accessible_name(name);
            follow_focus(ui, &response, palette);
            entered |= is_entered(ui, &response);
            if let Some(check) = check.filter(|check| check.field == which) {
                say_check(ui, &check.text);
            }
            response
        };
        let path = field(ui, Field::Folder, "Folder", r"C:\logs", &mut self.folder);
        field(
            ui,
            Field::Include,
            "Files to open, such as *.log; *.txt",
            "all files",
            &mut self.include,
        );
        field(
            ui,
            Field::Exclude,
            "Files and subfolders to leave out, such as *.gz; archive",
            "none",
            &mut self.exclude,
        );
        field(
            ui,
            Field::Limit,
            "At most so many files",
            "",
            &mut self.limit,
        );
        if std::mem::take(&mut self.takes_focus) {
            path.request_focus();
        }
        let subfolders = check_box(
            ui,
            palette,
            &mut self.with_subfolders,
            "Also files in subfolders",
        );
        follow_focus(ui, &subfolders, palette);
        let (open, most) = (session.tabs().len(), session.tab_limit().get());
        ui.weak(format!(
            "{} of {} possible tabs are open.",
            grouped(open as u64),
            grouped(most as u64)
        ));
        Asked {
            opens: entered,
            cancels: false,
        }
    }

    /// What was entered, or what is wrong with it.
    fn chosen(&self) -> Result<Chosen, Check> {
        // Explorer's "Copy as path" puts it in quotes.
        let folder = self.folder.trim().trim_matches('"');
        if folder.is_empty() {
            return Err(Check::new(Field::Folder, "Enter the path of a folder."));
        }
        let limit = whole_number(&self.limit).and_then(|limit| usize::try_from(limit).ok());
        let limit =
            limit.ok_or_else(|| Check::new(Field::Limit, "Enter a whole number of files."))?;
        let include = masks(&self.include).map_err(|error| Check::new(Field::Include, error))?;
        let exclude = masks(&self.exclude).map_err(|error| Check::new(Field::Exclude, error))?;
        let options = WalkOptions::new(include, exclude, self.with_subfolders, limit);
        Ok(Chosen {
            folder: Path::new(folder).to_owned(),
            options: options.map_err(|error| Check::new(Field::Limit, error))?,
        })
    }
}

struct Asked {
    opens: bool,
    cancels: bool,
}

/// The masks in `text`. Nothing between two separators is no mask.
fn masks(text: &str) -> Result<Vec<FileMask>, WalkError> {
    let masks = text.split(BETWEEN_MASKS).map(str::trim);
    masks
        .filter(|mask| !mask.is_empty())
        .map(FileMask::new)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dialog(include: &str, exclude: &str, limit: &str) -> FolderDialog {
        FolderDialog {
            folder: r#" "C:\my logs" "#.to_owned(),
            include: include.to_owned(),
            exclude: exclude.to_owned(),
            limit: limit.to_owned(),
            ..FolderDialog::default()
        }
    }

    #[test]
    fn masks_are_read_with_spaces_and_commas_in_them() {
        let chosen = dialog(" *.log ;a, b.txt;; ", "*.gz", "1,000").chosen();
        let Ok(chosen) = chosen else {
            panic!("it was refused");
        };
        assert_eq!(chosen.folder, Path::new(r"C:\my logs"));
        let mask = |text| FileMask::new(text).unwrap_or_else(|error| panic!("{error}"));
        let expected = WalkOptions::new(
            vec![mask("*.log"), mask("a, b.txt")],
            vec![mask("*.gz")],
            false,
            1_000,
        );
        assert_eq!(Some(chosen.options), expected.ok());
    }

    #[test]
    fn what_is_wrong_is_said() {
        for (dialog, field, expected) in [
            (
                dialog(r"*.log; sub\*.txt", "", "5"),
                Field::Include,
                "path separator",
            ),
            (dialog("", "a/b", "5"), Field::Exclude, "path separator"),
            (dialog("", "", "many"), Field::Limit, "whole number"),
            (dialog("", "", "0"), Field::Limit, "between 1 and"),
            (dialog("", "", "99999999"), Field::Limit, "between 1 and"),
            (FolderDialog::default(), Field::Folder, "path of a folder"),
        ] {
            match dialog.chosen() {
                Ok(_) => panic!("{expected} was not said"),
                Err(check) => {
                    assert!(check.text.contains(expected), "{check:?}");
                    assert_eq!(check.field, field, "{check:?}");
                }
            }
        }
    }
}
