use std::collections::BTreeMap;

use eframe::egui::{Align2, Button, Color32, FontId, Painter, Pos2, Rect, Ui, pos2};
use logsy_io::ResetReason;
use logsy_model::SourceId;

use super::lay_out_text::{lay_out, log_text_format};
use super::number_text::grouped;
use super::row_list::{ListDone, RowList, Rows};
use super::{Palette, sizes};
use crate::{DisplayText, ListedBookmark, Marked, Workbench};

/// Columns of a line that are laid out, and that a screen reader is given.
const COLUMNS: usize = 1_000;

/// The list of the bookmarks of all open files.
pub(super) struct BookmarkList {
    list: RowList,
    /// Whether the user asked to export the bookmarks as evidence.
    exports: bool,
}

impl Default for BookmarkList {
    fn default() -> Self {
        Self {
            list: RowList::new("bookmarks"),
            exports: false,
        }
    }
}

/// One row of the list.
struct Listed<'a> {
    annotation: Option<&'a str>,
    marked: Marked,
    line: u64,
    source: SourceId,
    /// Why nothing goes to it, if so.
    reason: Option<&'static str>,
}

impl BookmarkList {
    /// Takes the keyboard.
    pub(super) fn take_focus(&mut self) {
        self.list.take_focus();
    }

    /// Whether the user asked to export the bookmarks as evidence since the
    /// last call.
    pub(super) fn take_export_asked(&mut self) -> bool {
        std::mem::take(&mut self.exports)
    }

    /// Draws the list, goes to what the user picks, and removes what the user
    /// asks for. Returns whether the user leaves it with Escape.
    pub(super) fn draw(
        &mut self,
        ui: &mut Ui,
        palette: &Palette,
        workbench: &mut Workbench,
    ) -> bool {
        if workbench.note_draft().is_some() {
            if super::note_editor::draw(ui, palette, workbench) {
                self.take_focus();
            }
            return false;
        }
        let listed = workbench.listed_bookmarks();
        let mut edit = None;
        let listed: Vec<Listed> = listed.iter().map(|one| row(workbench, one)).collect();
        let names = names(workbench);
        let name = |source| names.get(&source).map_or("", String::as_str);
        let removes = ui.horizontal(|ui| {
            // First, so that Shift + Tab from the list still reaches the
            // note and Remove as before.
            let export = ui.add_enabled(!listed.is_empty(), Button::new("Export evidence…"));
            super::focus_mark::mark_focus(ui, &export, palette);
            self.exports |= export.clicked();
            let marked = self.list.marked();
            let editor = ui.add_enabled(marked.is_some(), Button::new("Edit note"));
            super::focus_mark::mark_focus(ui, &editor, palette);
            if editor.clicked() {
                edit = marked;
            }
            let remove = ui.add_enabled(marked.is_some(), Button::new("Remove"));
            super::focus_mark::mark_focus(ui, &remove, palette);
            let removes = remove
                .on_hover_text("Remove the marked bookmark (Delete)")
                .clicked();
            let files = listed.iter().map(|one| one.source);
            let mut said = summary(listed.len(), files, name);
            if !listed.is_empty() {
                let current = listed.iter().filter(|row| row.reason.is_none()).count();
                said.push_str(&format!(", {} current", grouped(current as u64)));
            }
            ui.weak(said);
            marked.filter(|_| removes)
        });
        if listed.is_empty() {
            ui.label(
                "Ctrl + F2 sets a bookmark on the marked line, and so does a click on a number.",
            );
        }
        let look = BookmarkLook::new(ui, palette, &listed, name);
        let draw = |painter: &Painter, place: Rect, index: u64| {
            if let Some(one) = at(&listed, index) {
                look.draw_row(painter, place, one, name(one.source), workbench);
            }
        };
        let speak = |index: u64| {
            let one = at(&listed, index);
            one.map_or_else(String::new, |one| spoken(one, name(one.source), workbench))
        };
        let rows = Rows {
            name: "Bookmarks",
            count: listed.len() as u64,
            draw: &draw,
            speak: &speak,
        };
        let ListDone {
            shown,
            picked,
            removed,
            left,
        } = self.list.draw(ui, palette, &rows);

        let marks = |from: u64, to: u64| -> Vec<Marked> {
            (from..to)
                .filter_map(|index| at(&listed, index))
                .filter(|one| one.reason.is_none())
                .map(|one| one.marked)
                .collect()
        };
        let around = shown.end - shown.start;
        let near = marks(shown.start.saturating_sub(around), shown.end + around);
        let visible = marks(shown.start, shown.end);
        let removed = removed.or(removes.inner);
        if let Some(one) = removed.and_then(|index| at(&listed, index)) {
            workbench.begin_note(one.marked, true);
        } else if let Some(one) = edit.and_then(|index| at(&listed, index)) {
            workbench.begin_note(one.marked, false);
        } else if let Some(one) = picked.and_then(|index| at(&listed, index)) {
            workbench.go_to_bookmark(one.marked);
        }
        workbench.read_bookmarks(&visible, &near);
        if edit.is_some() || picked.is_some() || removed.is_some() {
            // Parts that are drawn already show what was before.
            ui.ctx().request_repaint();
        }
        left
    }
}

fn at<'a>(listed: &'a [Listed<'a>], index: u64) -> Option<&'a Listed<'a>> {
    listed.get(usize::try_from(index).ok()?)
}

fn row<'a>(workbench: &Workbench, one: &ListedBookmark<'a>) -> Listed<'a> {
    let bookmark = one.bookmark;
    let source = workbench.session().source(bookmark.source);
    let file = source.and_then(|source| source.file());
    let reason = if one.unverified {
        Some(match source.map(|s| s.stage()) {
            Some(crate::SourceStage::Opening) => "unverified: opening file",
            Some(crate::SourceStage::Failed { .. }) => "unverified: file could not be opened",
            _ => "unverified: no matching evidence",
        })
    } else if !one.stale {
        None
    } else if file.is_some_and(|file| file.generation == bookmark.generation) {
        Some("stale: its text is another one now")
    } else {
        Some(match file.and_then(|file| file.changed) {
            Some(ResetReason::Truncated) => "stale: the file was truncated since",
            Some(ResetReason::Reopened) => "stale: the file was lost and opened again since",
            Some(ResetReason::Replaced) | None => "stale: the file was rotated or replaced since",
        })
    };
    Listed {
        annotation: one.annotation,
        marked: one.marked,
        line: bookmark.line,
        source: bookmark.source,
        reason,
    }
}

/// The name of each open file, as its tab has it.
fn names(workbench: &Workbench) -> BTreeMap<SourceId, String> {
    let session = workbench.session();
    let mut names = BTreeMap::new();
    for (tab, title) in session.tab_titles() {
        if let Some(source) = session.tab(tab).and_then(|tab| tab.source()) {
            // The first tab on a file has its name without a number.
            names.entry(source).or_insert(title);
        }
    }
    names
}

/// How many bookmarks there are, and where: in the file by its name when
/// they are all in one.
fn summary<'n>(
    count: usize,
    sources: impl Iterator<Item = SourceId>,
    name: impl Fn(SourceId) -> &'n str,
) -> String {
    let files = sources.collect::<std::collections::BTreeSet<_>>();
    let bookmarks = if count == 1 { "bookmark" } else { "bookmarks" };
    let count = grouped(count as u64);
    match (files.len(), files.first()) {
        (0, _) => "No bookmarks in the open files".to_owned(),
        (1, Some(&only)) if !name(only).is_empty() => {
            format!("{count} {bookmarks} in {}", name(only))
        }
        (1, _) => format!("{count} {bookmarks} in 1 file"),
        (files, _) => format!("{count} {bookmarks} in {files} files"),
    }
}

/// What the rows of the list have in common.
struct BookmarkLook<'a> {
    palette: &'a Palette,
    font: FontId,
    numbers: FontId,
    names: FontId,
    /// Where the names begin, after the numbers.
    names_at: f32,
    /// Where the texts begin, after the names.
    texts_at: f32,
}

impl<'a> BookmarkLook<'a> {
    fn new<'n>(
        ui: &Ui,
        palette: &'a Palette,
        listed: &[Listed],
        name: impl Fn(SourceId) -> &'n str,
    ) -> Self {
        let numbers = FontId::monospace(sizes::LINE_NUMBERS);
        let names = FontId::proportional(sizes::INTERFACE_TEXT);
        let width = |text: String, font: &FontId| {
            let painter = ui.painter();
            let galley = painter.layout_no_wrap(text, font.clone(), palette.muted_text);
            galley.size().x
        };
        let last = listed.iter().map(|one| one.line).max().unwrap_or(1);
        let digits = (last.max(1).ilog10() + 1).max(sizes::MIN_LINE_DIGITS);
        let names_at = width("0".repeat(digits as usize), &numbers) + 4.0 * sizes::SPACE;
        let sources: std::collections::BTreeSet<_> = listed.iter().map(|one| one.source).collect();
        let widest = sources
            .into_iter()
            .map(|source| width(name(source).to_owned(), &names))
            .fold(0.0, f32::max);
        Self {
            palette,
            font: FontId::monospace(sizes::LOG_TEXT),
            numbers,
            names,
            names_at,
            texts_at: names_at + widest.min(sizes::LIST_NAME) + 4.0 * sizes::SPACE,
        }
    }

    fn draw_row(
        &self,
        painter: &Painter,
        place: Rect,
        one: &Listed,
        name: &str,
        workbench: &Workbench,
    ) {
        let at = |x: f32| pos2(place.min.x + x, place.center().y);
        painter.text(
            at(self.names_at - 2.0 * sizes::SPACE),
            Align2::RIGHT_CENTER,
            one.line,
            self.numbers.clone(),
            self.palette.muted_text,
        );
        let mut room = place;
        room.max.x = place.min.x + self.texts_at - 2.0 * sizes::SPACE;
        painter
            .with_clip_rect(painter.clip_rect().intersect(room))
            .text(
                at(self.names_at),
                Align2::LEFT_CENTER,
                name,
                self.names.clone(),
                self.palette.secondary_text,
            );
        let mut at = at(self.texts_at);
        if matches!(one.marked, Marked::Event(_)) {
            at.x += painter
                .text(
                    at,
                    Align2::LEFT_CENTER,
                    "event",
                    self.names.clone(),
                    self.palette.secondary_text,
                )
                .width()
                + sizes::SPACE;
        }
        if one.reason.is_some() {
            self.draw_note(painter, at, &description(one), self.palette.secondary_text);
            return;
        }
        // Reserve half the remaining row for each preview, even for very long text.
        let mut room = place;
        if let Some(annotation) = one.annotation {
            let split = f32::midpoint(at.x, place.right());
            let preview = DisplayText::new(annotation, 0, COLUMNS);
            self.draw_note(
                painter,
                pos2(split + sizes::SPACE, at.y),
                &format!("Note: {}", preview.text()),
                self.palette.secondary_text,
            );
            room.max.x = split - sizes::SPACE;
        }
        let painter = &painter.with_clip_rect(painter.clip_rect().intersect(room));
        let note = |text: &str| self.draw_note(painter, at, text, self.palette.secondary_text);
        match workbench.bookmark_text(one.marked) {
            Some(Ok(line)) => {
                let text = DisplayText::new(&line.text, 0, COLUMNS);
                let galley = lay_out(painter, &text, [], f32::INFINITY, |kind, _| {
                    log_text_format(self.palette, &self.font, kind)
                });
                let top = at.y - galley.size().y / 2.0;
                painter.galley(pos2(at.x, top), galley, self.palette.primary_text);
            }
            Some(Err(reason)) => note(&format!("cannot be read: {reason}")),
            None => note("..."),
        }
    }

    fn draw_note(&self, painter: &Painter, at: Pos2, note: &str, color: Color32) {
        painter.text(at, Align2::LEFT_CENTER, note, self.names.clone(), color);
    }
}

fn spoken(one: &Listed, name: &str, workbench: &Workbench) -> String {
    let place = format!(
        "{name}, {} {}, {}",
        kind(one),
        grouped(one.line),
        description(one)
    );
    match (one.reason, workbench.bookmark_text(one.marked)) {
        (Some(_), _) => place,
        (None, Some(Ok(line))) => {
            let text = DisplayText::new(&line.text, 0, COLUMNS);
            format!("{place}: {}", text.text())
        }
        (None, Some(Err(_)) | None) => place,
    }
}

fn kind(one: &Listed) -> &'static str {
    if matches!(one.marked, Marked::Event(_)) {
        "event"
    } else {
        "line"
    }
}
fn description(one: &Listed) -> String {
    let mut result = one.reason.unwrap_or("current").to_owned();
    if let Some(note) = one.annotation {
        result.push_str(" - Note: ");
        result.push_str(DisplayText::new(note, 0, COLUMNS).text());
    }
    result
}
