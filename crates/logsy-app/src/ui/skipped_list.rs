use std::collections::VecDeque;

use eframe::egui::{Align2, FontId, Painter, Rect, Ui, pos2};

use super::number_text::grouped;
use super::row_list::{RowList, Rows};
use super::{Palette, sizes};
use crate::{DisplayText, FolderReport, SkippedSource};

/// Folders whose skipped entries are kept, the newest ones.
const FOLDERS: usize = 5;
/// Columns of a text that are laid out, and that a screen reader is given.
const COLUMNS: usize = 1_000;

/// Everything that was left out of the folders opened last, with the reason
/// for each.
pub(super) struct SkippedList {
    list: RowList,
    /// The newest first.
    folders: VecDeque<FolderReport>,
}

impl Default for SkippedList {
    fn default() -> Self {
        Self {
            list: RowList::new("skipped files"),
            folders: VecDeque::new(),
        }
    }
}

impl SkippedList {
    /// Keeps what `report` left out, if there is anything.
    pub(super) fn add(&mut self, report: FolderReport) {
        if !report.skipped.is_empty() {
            self.folders.push_front(report);
            self.folders.truncate(FOLDERS);
        }
    }

    /// Takes the keyboard.
    pub(super) fn take_focus(&mut self) {
        self.list.take_focus();
    }

    /// Draws the list. Returns whether the user leaves it with Escape.
    pub(super) fn draw(&mut self, ui: &mut Ui, palette: &Palette) -> bool {
        let folders = &self.folders;
        let count: usize = folders.iter().map(|folder| folder.skipped.len()).sum();
        let count_text = grouped(count as u64);
        ui.weak(match folders.len() {
            0 => "Nothing was left out of a folder".to_owned(),
            1 => format!("{count_text} left out of the folder opened last"),
            more => format!("{count_text} left out of the last {more} folders"),
        });
        let draw = |painter: &Painter, place: Rect, index: u64| {
            if let Some(skipped) = at(folders, index) {
                painter.text(
                    pos2(place.min.x + 2.0 * sizes::SPACE, place.center().y),
                    Align2::LEFT_CENTER,
                    text(skipped),
                    FontId::proportional(sizes::INTERFACE_TEXT),
                    palette.primary_text,
                );
            }
        };
        let speak = |index: u64| at(folders, index).map_or_else(String::new, text);
        let rows = Rows {
            name: "Skipped files",
            count: count as u64,
            draw: &draw,
            speak: &speak,
        };
        self.list.draw(ui, palette, &rows).left
    }
}

fn at(folders: &VecDeque<FolderReport>, index: u64) -> Option<&SkippedSource> {
    let mut index = usize::try_from(index).ok()?;
    for folder in folders {
        if let Some(skipped) = folder.skipped.get(index) {
            return Some(skipped);
        }
        index -= folder.skipped.len();
    }
    None
}

/// The entry and the reason, on one line. A name can hold characters that
/// cannot be seen.
fn text(skipped: &SkippedSource) -> String {
    DisplayText::new(&skipped.to_string(), 0, COLUMNS)
        .text()
        .to_owned()
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use logsy_platform::SkipReason;

    use super::*;
    use crate::SkipCause;

    fn report(folder: usize, skipped: usize) -> FolderReport {
        let folder = PathBuf::from(format!(r"C:\{folder}"));
        let entries = (0..skipped).map(|entry| SkippedSource {
            path: folder.join(entry.to_string()),
            cause: SkipCause::Walk(SkipReason::AccessDenied),
        });
        FolderReport {
            skipped: entries.collect(),
            folder: folder.clone(),
            opened: 1,
            already_open: 0,
            over_limit: 0,
            no_room: 0,
        }
    }

    #[test]
    fn the_folders_opened_last_are_kept_the_newest_first() {
        let mut list = SkippedList::default();
        for folder in 0..8 {
            list.add(report(folder, 2));
            list.add(report(100, 0));
        }
        let paths: Vec<String> = (0..)
            .map_while(|index| at(&list.folders, index))
            .map(|skipped| skipped.path.display().to_string())
            .collect();
        let expected = (3..8)
            .rev()
            .flat_map(|folder| [0, 1].map(|entry| format!(r"C:\{folder}\{entry}")));
        assert_eq!(paths, expected.collect::<Vec<_>>());
        assert!(text(&list.folders[0].skipped[0]).contains("permission"));
    }
}
