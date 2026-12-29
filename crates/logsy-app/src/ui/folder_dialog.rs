use std::path::{Path, PathBuf};

use eframe::egui::{Id, TextEdit, Ui};
use logsy_platform::{FileMask, PickKind, PickRequest, WalkError, WalkOptions};

use super::dialog::{DialogFrame, say_check, show_framed};
use super::entered::is_entered;
use super::focus_mark::{follow_focus, mark_focus};
use super::form;
use super::number_text::{grouped, whole_number};
use super::path_field::browse_button;
use super::picker::{self, PickFor};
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
    /// Whether the fields for which files are shown. Most folders are opened
    /// whole, so they wait behind one line that says what will be opened.
    shows_files: bool,
    /// Whether the first of them takes the keyboard in the next frame.
    files_take_focus: bool,
    /// Browse… takes the keyboard back after a picker that was cancelled.
    browse_takes_focus: bool,
}

const FOLDER: &str = "Folder";
const WHICH_FILES: &str = "Which files";
const FILES_TO_OPEN: &str = "Files to open";
const LEAVE_OUT: &str = "Leave out";
const MOST_FILES: &str = "Most files";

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
        self.shows_files = false;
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

    /// Draws the fields as a form: the folder first, alone with whether
    /// its subfolders count, and which files in one line until the user
    /// asks to change them. A check about one of those shows them.
    fn draw_fields(&mut self, ui: &mut Ui, palette: &Palette, session: &Session) -> Asked {
        let mut entered = false;
        if self
            .check
            .as_ref()
            .is_some_and(|check| check.field != Field::Folder)
        {
            self.shows_files = true;
        }
        // The folder chosen in the picker goes in the field, which takes the
        // keyboard; after a cancel, Browse… has it again.
        match picker::answer(ui, PickFor::Folder) {
            Some(Some(path)) => {
                self.folder = path.display().to_string();
                self.check = None;
                self.takes_focus = true;
            }
            Some(None) => self.browse_takes_focus = true,
            None => {}
        }
        let check = self.check.as_ref();
        let labels = [FOLDER, WHICH_FILES, FILES_TO_OPEN, LEAVE_OUT, MOST_FILES];
        let takes_focus = std::mem::take(&mut self.takes_focus);
        let browse_focus = std::mem::take(&mut self.browse_takes_focus);
        let files_take_focus = std::mem::take(&mut self.files_take_focus);
        let summary = self.summary();
        let Self {
            folder,
            include,
            exclude,
            limit,
            with_subfolders,
            shows_files,
            files_take_focus: asks_focus,
            ..
        } = self;
        form::form(ui, "open folder", &labels, |ui, shape| {
            let mut field = |ui: &mut Ui,
                             which: Field,
                             (label, name): (&str, &str),
                             hint: &str,
                             text: &mut String| {
                form::row(ui, label, |ui| {
                    // The folder has Browse… beside it.
                    let browses = which == Field::Folder;
                    let width = if browses {
                        shape.control - sizes::BROWSE_BUTTON - sizes::GAP
                    } else {
                        shape.control
                    };
                    let row = ui.horizontal(|ui| {
                        let field = TextEdit::singleline(&mut *text)
                            .id(Id::unique(("folder dialog", which as u8)))
                            .hint_text(hint)
                            .desired_width(width);
                        let response = ui.add(field).accessible_name(name);
                        if browses {
                            let browse = browse_button(ui, palette, "Browse for a folder");
                            if browse_focus {
                                browse.request_focus();
                            }
                            if browse.clicked() {
                                let typed = text.trim().trim_matches('"');
                                let request = PickRequest {
                                    kind: PickKind::Folder,
                                    title: "Open folder".to_owned(),
                                    start: (!typed.is_empty()).then(|| typed.into()),
                                };
                                picker::ask(ui, PickFor::Folder, request);
                            }
                        }
                        response
                    });
                    let response = row.inner;
                    follow_focus(ui, &response, palette);
                    entered |= is_entered(ui, &response);
                    if let Some(check) = check.filter(|check| check.field == which) {
                        say_check(ui, &check.text);
                    }
                    response
                })
            };
            let path = field(ui, Field::Folder, (FOLDER, FOLDER), r"C:\logs", folder);
            if takes_focus {
                path.request_focus();
            }
            form::row(ui, "", |ui| {
                let subfolders =
                    check_box(ui, palette, with_subfolders, "Also files in subfolders");
                follow_focus(ui, &subfolders, palette);
            });
            if !*shows_files {
                form::row(ui, WHICH_FILES, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(summary);
                        let change = ui.button("Change…");
                        follow_focus(ui, &change, palette);
                        if change.clicked() {
                            *shows_files = true;
                            *asks_focus = true;
                        }
                    });
                });
                return;
            }
            let first = field(
                ui,
                Field::Include,
                (FILES_TO_OPEN, "Files to open, such as *.log; *.txt"),
                "All files, or such as *.log; *.txt",
                include,
            );
            if files_take_focus {
                first.request_focus();
            }
            field(
                ui,
                Field::Exclude,
                (
                    LEAVE_OUT,
                    "Files and subfolders to leave out, such as *.gz; archive",
                ),
                "Nothing, or such as *.gz; archive",
                exclude,
            );
            field(
                ui,
                Field::Limit,
                (MOST_FILES, "At most so many files"),
                "",
                limit,
            );
            let (open, most) = (session.tabs().len(), session.tab_limit().get());
            form::row(ui, "", |ui| {
                ui.weak(format!(
                    "{} of {} possible tabs are open.",
                    grouped(open as u64),
                    grouped(most as u64)
                ));
            });
        });
        Asked {
            opens: entered,
            cancels: false,
        }
    }

    /// Which files will be opened, in words, for while their fields wait.
    fn summary(&self) -> String {
        let include = self.include.trim();
        let files = if include.is_empty() {
            "All files".to_owned()
        } else {
            include.to_owned()
        };
        let limit = whole_number(&self.limit).map_or_else(|| self.limit.clone(), grouped);
        let mut summary = format!("{files}, at most {limit}");
        let exclude = self.exclude.trim();
        if !exclude.is_empty() {
            summary.push_str(&format!(", not {exclude}"));
        }
        summary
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
    fn the_summary_says_which_files_in_words() {
        assert_eq!(dialog("", "", "1000").summary(), "All files, at most 1,000");
        assert_eq!(
            dialog(" *.log ", "*.gz", "5").summary(),
            "*.log, at most 5, not *.gz"
        );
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
