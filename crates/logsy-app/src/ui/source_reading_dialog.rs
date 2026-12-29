//! Analyze ▸ How sources are read…: every open source in a table, with its
//! profile, its time zone when the profile needs one, its state, and the
//! button that opens its setup drawer. "Use all suggestions" sets only the
//! rows whose suggestion needs nothing more. It keeps what is entered until
//! it is applied.

use eframe::egui::{Button, Grid, Ui, vec2};
use logsy_model::SourceId;
use logsy_parser::{BuiltinProfile, ParserProfile, ProfileLimits};

use super::dialog::{DialogFrame, show_framed};
use super::focus_mark::mark_focus;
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
            purpose: "A file that is not read is left out of the timeline and charts.",
            width: sizes::READING_DIALOG,
        };
        let alone = self.rows.iter().filter(|row| row.takes_suggestion_alone());
        let alone = alone.count();
        let modal = show_framed(
            ui,
            palette,
            frame,
            |ui| self.draw_content(ui, palette),
            |ui, asked| draw_footer(ui, palette, alone, asked),
        );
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
        let sources = if count == 1 { "source" } else { "sources" };
        ui.label(format!(
            "{count} open {sources} · {read} read · {} not read.",
            count - read
        ));
        ui.add_space(sizes::GROUP_GAP - ui.spacing().item_spacing.y);
        // The rows are one table, so that the profiles, states and buttons
        // of every source line up, 8 apart (owner: one structure).
        Grid::new("how sources are read")
            .num_columns(3)
            .spacing(vec2(sizes::GROUP_GAP, sizes::GAP))
            .show(ui, |ui| {
                for (index, row) in self.rows.iter_mut().enumerate() {
                    let is_first = takes_focus && index == 0;
                    let done = row.draw(ui, palette, &self.names, is_first);
                    asked.applies |= done.entered;
                    if done.opens_drawer {
                        asked.opens_drawer = Some(index);
                    }
                }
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

/// The buttons at the foot of the dialog: the suggestions for every row
/// that needs nothing more, `alone`, then Apply and Cancel.
fn draw_footer(ui: &mut Ui, palette: &Palette, alone: usize, asked: &mut Asked) {
    let text = format!("Use all suggestions ({alone})");
    let uses = ui.add_enabled(alone > 0, Button::new(text));
    mark_focus(ui, &uses, palette);
    asked.uses_suggestions = uses.clicked();
    let apply = add_primary(ui, palette, true, "Apply");
    mark_focus(ui, &apply, palette);
    asked.applies |= apply.clicked();
    let cancel = ui.button("Cancel");
    mark_focus(ui, &cancel, palette);
    asked.cancels = cancel.clicked();
}
