use std::path::{Path, PathBuf};

use eframe::egui::{Align2, Button, FontId, Painter, Rect, Ui, pos2};
use logsy_platform::OpenFailure;

use super::row_list::{ListDone, RowList, Rows};
use super::{Palette, sizes};
use crate::{DisplayText, RecentCheck, RecentList, RecentRow, SessionHistory};

/// Columns of a path that are laid out, and that a screen reader is given.
const COLUMNS: usize = 1_000;

/// The list of recent files: in the panel below the log, or in the empty
/// window.
pub(super) struct RecentFilesList {
    list: RowList,
}

impl Default for RecentFilesList {
    fn default() -> Self {
        Self {
            list: RowList::new("recent files"),
        }
    }
}

/// What the user did in the list.
#[derive(Debug, Default)]
pub(super) struct RecentDone {
    /// The file to open.
    pub(super) open: Option<PathBuf>,
    /// Escape was pressed.
    pub(super) left: bool,
}

impl RecentFilesList {
    /// Takes the keyboard.
    pub(super) fn take_focus(&mut self) {
        self.list.take_focus();
    }

    /// Draws the list, and removes from it what the user asks for.
    pub(super) fn draw(
        &mut self,
        ui: &mut Ui,
        palette: &Palette,
        recent: &mut RecentList,
        history: &SessionHistory,
    ) -> RecentDone {
        let files = recent.rows(history);
        let (removes, clears) = ui
            .horizontal(|ui| {
                let marked = self.list.marked();
                let remove = ui
                    .add_enabled(marked.is_some(), Button::new("Remove"))
                    .on_hover_text(
                        "Remove the marked file from the list (Delete). It is not deleted",
                    );
                let clear = ui
                    .add_enabled(!files.is_empty(), Button::new("Remove all"))
                    .on_hover_text("Forget every file of the list. No file is deleted");
                if !recent.is_stored() {
                    ui.weak("This list is not kept: Windows names no folder for it.");
                } else if files.is_empty() {
                    ui.weak("No recent files");
                }
                (marked.filter(|_| remove.clicked()), clear.clicked())
            })
            .inner;
        let widest = files
            .iter()
            .map(|file| {
                let name = FontId::proportional(sizes::INTERFACE_TEXT);
                let name =
                    ui.painter()
                        .layout_no_wrap(name_of(&file.path), name, palette.primary_text);
                name.size().x
            })
            .fold(0.0, f32::max)
            .min(sizes::LIST_NAME);
        let draw = |painter: &Painter, place: Rect, index: u64| {
            if let Some(file) = at(&files, index) {
                draw_row(painter, palette, place, widest, file);
            }
        };
        let speak = |index: u64| at(&files, index).map_or_else(String::new, spoken);
        let rows = Rows {
            name: "Recent files",
            count: files.len() as u64,
            draw: &draw,
            speak: &speak,
        };
        let ListDone {
            picked,
            removed,
            left,
            ..
        } = self.list.draw(ui, palette, &rows);

        let open = picked.and_then(|index| at(&files, index));
        let removed = removed.or(removes).and_then(|index| at(&files, index));
        if clears {
            recent.clear(history);
        } else if let Some(file) = removed {
            recent.remove(&file.path);
        }
        if clears || removed.is_some() {
            ui.ctx().request_repaint();
        }
        RecentDone {
            open: open.map(|file| file.path.clone()),
            left,
        }
    }
}

fn at(files: &[RecentRow], index: u64) -> Option<&RecentRow> {
    files.get(usize::try_from(index).ok()?)
}

/// The columns: name, state, folder.
fn draw_row(painter: &Painter, palette: &Palette, place: Rect, widest: f32, file: &RecentRow) {
    let font = FontId::proportional(sizes::INTERFACE_TEXT);
    let mut left = place.min.x + 2.0 * sizes::SPACE;
    let columns = [
        (name_of(&file.path), widest, palette.primary_text),
        (
            state_of(file).to_owned(),
            sizes::LIST_STATE,
            palette.secondary_text,
        ),
        (folder_of(&file.path), f32::INFINITY, palette.muted_text),
    ];
    for (text, width, color) in columns {
        let room = Rect::from_min_max(
            pos2(left, place.min.y),
            pos2((left + width).min(place.max.x), place.max.y),
        );
        painter
            .with_clip_rect(painter.clip_rect().intersect(room))
            .text(
                pos2(left, place.center().y),
                Align2::LEFT_CENTER,
                text,
                font.clone(),
                color,
            );
        left += width + 3.0 * sizes::SPACE;
    }
}

/// A part of a path as it can be shown: a name can hold characters that cannot
/// be seen.
fn shown(text: &std::ffi::OsStr) -> String {
    let text = text.to_string_lossy();
    DisplayText::new(&text, 0, COLUMNS).text().to_owned()
}

fn name_of(path: &Path) -> String {
    shown(path.file_name().unwrap_or(path.as_os_str()))
}

fn folder_of(path: &Path) -> String {
    path.parent()
        .map_or_else(String::new, |folder| shown(folder.as_os_str()))
}

/// In words, because a colour alone would not tell.
fn state_of(file: &RecentRow) -> &'static str {
    match (file.is_open, file.check) {
        (Some(true), _) => "open",
        (_, RecentCheck::Unavailable(reason)) => match reason {
            OpenFailure::NotFound => "missing",
            OpenFailure::AccessDenied => "no permission to read it",
            OpenFailure::InUse => "locked by another program",
            OpenFailure::IsDirectory => "is a folder now",
            _ => "cannot be reached",
        },
        (_, RecentCheck::Checking) => "looking for it",
        (Some(false), _) => "closed in this session",
        (None, RecentCheck::NotChecked | RecentCheck::Available) => "",
    }
}

fn spoken(file: &RecentRow) -> String {
    let state = match state_of(file) {
        "" => String::new(),
        state => format!(", {state}"),
    };
    let (name, folder) = (name_of(&file.path), folder_of(&file.path));
    format!("{name}{state}, in {folder}")
}
