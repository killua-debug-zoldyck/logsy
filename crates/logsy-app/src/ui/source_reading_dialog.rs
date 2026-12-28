//! Analyze ▸ How sources are read…: every open source in a table, with its
//! profile, its time zone when the profile needs one, its state, and the
//! button that opens its setup drawer. "Use all suggestions" sets only the
//! rows whose suggestion needs nothing more. It keeps what is entered until
//! it is applied.

use eframe::egui::{Button, ScrollArea, Ui};
use logsy_model::SourceId;
use logsy_parser::{BuiltinProfile, ParserProfile, ProfileLimits};

use super::dialog::{DialogFrame, show_titled};
use super::focus_mark::follow_focus;
use super::source_reading_row::{TableRow, safe};
use super::{Palette, sizes};
use crate::source_reading::ReadingDraft;
use crate::ui::buttons::add_primary;
use crate::{Suggested, Workbench};

/// The dialog. What is entered is dropped unless it is applied.
#[derive(Default)]
pub(super) struct SourceReadingDialog {
    rows: Vec<TableRow>,
    /// The names of the built-in profiles, while it is open.
    names: Vec<(BuiltinProfile, String)>,
    is_open: bool,
    takes_focus: bool,
}

/// What the user did in the dialog that the window acts on.
pub(super) enum TableDone {
    /// The choices were taken; whether any is another than before.
    Applied(bool),
    /// The drawer of the source was asked for, with what was entered in its
    /// row. Nothing was applied.
    OpensDrawer(SourceId, ReadingDraft),
}

#[derive(Default)]
struct Asked {
    applies: bool,
    cancels: bool,
    uses_suggestions: bool,
    opens_drawer: Option<usize>,
}

impl SourceReadingDialog {
    /// Opens it with what the sources have now.
    pub(super) fn open(&mut self, workbench: &Workbench) {
        // Asking again must not drop what is entered.
        if self.is_open {
            return;
        }
        let session = workbench.session();
        let limits = ProfileLimits::default();
        let mut titles = session.source_titles();
        self.names = BuiltinProfile::ALL
            .into_iter()
            .filter_map(|builtin| Some((builtin, ParserProfile::name_of(builtin.text(), &limits)?)))
            .collect();
        self.rows = session
            .sources()
            .iter()
            .map(|source| {
                let title = titles.remove(&source.id()).unwrap_or_default();
                let draft = ReadingDraft::new(source.reading().clone());
                TableRow::new(source.id(), &title, draft)
            })
            .collect();
        self.is_open = !self.rows.is_empty();
        self.takes_focus = true;
    }

    /// Draws the dialog, if it is open.
    pub(super) fn draw(
        &mut self,
        ui: &Ui,
        palette: &Palette,
        workbench: &mut Workbench,
    ) -> Option<TableDone> {
        if !self.is_open {
            return None;
        }
        for row in &mut self.rows {
            // It asks once, and again only when that can give another answer.
            workbench.suggest_reading(row.source);
            row.label = workbench.reading_label(row.source);
            if let Some(Suggested::Ready(found)) = workbench.last_suggestion(row.source) {
                row.suggestion = Some(**found);
            }
        }
        let name = "How sources are read";
        let frame = DialogFrame {
            title: name,
            purpose: "How each open file is read: its times, levels and fields.",
            width: sizes::READING_DIALOG,
        };
        let modal = show_titled(ui, palette, frame, |ui| self.draw_content(ui, palette));
        let closes = modal.should_close();
        let asked = modal.inner;
        if asked.uses_suggestions {
            self.rows
                .iter_mut()
                .for_each(TableRow::use_suggestion_alone);
            ui.ctx().request_repaint();
        }
        let mut done = None;
        if let Some(index) = asked.opens_drawer
            && index < self.rows.len()
        {
            let row = self.rows.swap_remove(index);
            done = Some(TableDone::OpensDrawer(row.source, row.draft));
            self.is_open = false;
        } else if asked.applies {
            done = self.apply(workbench).map(TableDone::Applied);
        }
        if asked.cancels || closes {
            self.is_open = false;
        }
        if done.is_some() || !self.is_open {
            ui.ctx().request_repaint();
        }
        done
    }

    fn draw_content(&mut self, ui: &mut Ui, palette: &Palette) -> Asked {
        let mut asked = Asked::default();
        let takes_focus = std::mem::take(&mut self.takes_focus);
        let read = self
            .rows
            .iter()
            .filter(|row| row.draft.before().profile.is_some());
        let read = read.count();
        let count = self.rows.len();
        // What a small window has no room for scrolls; the buttons stay.
        let height = ui.ctx().content_rect().height() - sizes::DIALOG_CHROME;
        ScrollArea::vertical()
            .max_height(height.clamp(sizes::CONTROL_HEIGHT, sizes::READING_SOURCES))
            .min_scrolled_height(sizes::CONTROL_HEIGHT)
            .show(ui, |ui| {
                let sources = if count == 1 { "source" } else { "sources" };
                ui.label(format!(
                    "{count} open {sources} · {read} read · {} not read. Sources without a \
                     profile are left out of the timeline and charts. Nothing is chosen for you.",
                    count - read
                ));
                for (index, row) in self.rows.iter_mut().enumerate() {
                    ui.separator();
                    let is_first = takes_focus && index == 0;
                    let done = row.draw(ui, palette, &self.names, is_first);
                    asked.applies |= done.entered;
                    if done.opens_drawer {
                        asked.opens_drawer = Some(index);
                    }
                }
            });
        ui.separator();
        let alone = self.rows.iter().filter(|row| row.takes_suggestion_alone());
        let alone = alone.count();
        ui.horizontal_wrapped(|ui| {
            let text = format!("Use all suggestions ({alone})");
            let uses = ui.add_enabled(alone > 0, Button::new(text));
            follow_focus(ui, &uses, palette);
            asked.uses_suggestions = uses.clicked();
            let apply = add_primary(ui, palette, true, "Apply");
            follow_focus(ui, &apply, palette);
            asked.applies |= apply.clicked();
            let cancel = ui.button("Cancel");
            follow_focus(ui, &cancel, palette);
            asked.cancels = cancel.clicked();
        });
        asked
    }

    /// Takes the choices if all of them can be taken. Returns whether any is
    /// another than before.
    fn apply(&mut self, workbench: &mut Workbench) -> Option<bool> {
        let mut choices = Vec::new();
        for row in &mut self.rows {
            match row.draft.applicable() {
                Ok(choice) => {
                    row.problem = None;
                    choices.push((row.source, choice, row.declines, row.draft.before().clone()));
                }
                Err(problem) => row.problem = Some(safe(&format!("{}: {problem}", row.title))),
            }
        }
        if choices.len() < self.rows.len() {
            return None;
        }
        let mut is_changed = false;
        for (source, choice, declines, before) in choices {
            is_changed |= choice != before;
            let taken = if declines {
                workbench.decline_reading(source)
            } else {
                workbench.set_reading(source, choice)
            };
            // Its sizes and year were checked.
            if taken.is_err() {
                return None;
            }
        }
        self.is_open = false;
        Some(is_changed)
    }
}
