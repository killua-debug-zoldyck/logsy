//! The dialog that edits the user's highlight rules: their order,
//! patterns and styles. They are checked on a worker when applied.

use eframe::egui::{Button, Id, ScrollArea, TextEdit, Ui};

use super::dialog::{DialogFrame, say_check, show_framed};
use super::entered::is_entered;
use super::focus_mark::follow_focus;
use super::highlight_rule_row::draw_rule;
use super::{Palette, sizes};
use crate::ui::buttons::add_primary;
use crate::{HighlightDraft, Workbench};

/// The dialog's name, which screen readers say.
const NAME: &str = "Highlight rules";
/// The label of the field that names the rules.
const NAME_LABEL: &str = "Name";

/// Edits a copy of the rules in use; nothing changes until they are applied.
#[derive(Default)]
pub(super) struct HighlightDialog {
    is_open: bool,
    draft: HighlightDraft,
    /// The rule whose pattern takes the keyboard in the next frame.
    focus: Option<usize>,
    /// Why the rules were not applied.
    reason: Option<String>,
}

/// What the user asked of the dialog as a whole.
#[derive(Default)]
struct Asked {
    applies: bool,
    turns_off: bool,
    cancels: bool,
}

impl HighlightDialog {
    /// Opens it on the rules in use, or on one empty rule.
    pub(super) fn open(&mut self, workbench: &Workbench) {
        let mut draft = HighlightDraft::of(workbench.highlight_rules());
        if draft.rules.is_empty() {
            draft.add();
        }
        *self = Self {
            is_open: true,
            draft,
            focus: Some(0),
            reason: None,
        };
    }

    /// Draws the dialog, if it is open, and applies what the user asks.
    pub(super) fn draw(&mut self, ui: &Ui, palette: &Palette, workbench: &mut Workbench) {
        if !self.is_open {
            return;
        }
        match workbench.take_highlights_applied() {
            Some(Ok(())) => {
                self.is_open = false;
                return;
            }
            Some(Err(reason)) => self.reason = Some(reason),
            None => {}
        }
        let is_applying = workbench.highlights_are_applying();
        let has_rules = workbench.highlight_rules().is_some();
        let frame = DialogFrame {
            title: NAME,
            purpose: "Applied to every open file. Where rules overlap, the higher one wins.",
            width: sizes::HIGHLIGHT_DIALOG,
        };
        let modal = show_framed(
            ui,
            palette,
            frame,
            |ui| self.draw_content(ui, palette, is_applying),
            |ui, asked| {
                asked.applies |= add_primary(ui, palette, true, "Apply").clicked();
                if has_rules {
                    asked.turns_off = ui.button("Turn off").clicked();
                }
                asked.cancels = ui.button("Cancel").clicked();
            },
        );
        let closes = modal.should_close();
        let asked = modal.inner;
        if asked.applies {
            self.reason = None;
            workbench.apply_highlights(&self.draft);
            // The answer comes from a worker, which wakes the window.
            ui.ctx().request_repaint();
        }
        if asked.turns_off {
            // Turning off compiles nothing, so it is never refused.
            let _ = workbench.set_highlight_rules(None);
            self.is_open = false;
        }
        if asked.cancels || closes {
            workbench.cancel_highlights();
            self.is_open = false;
        }
    }

    fn draw_content(&mut self, ui: &mut Ui, palette: &Palette, is_applying: bool) -> Asked {
        let mut asked = Asked::default();
        super::form::form(ui, "highlight rules form", &[NAME_LABEL], |ui, shape| {
            super::form::row(ui, NAME_LABEL, |ui| {
                let field = TextEdit::singleline(&mut self.draft.name)
                    .id(Id::unique("highlight rules name"))
                    .hint_text("Such as Payments")
                    .desired_width(shape.control);
                let name = ui.add(field).accessible_name("Name of the rules");
                follow_focus(ui, &name, palette);
                asked.applies |= is_entered(ui, &name);
            });
        });

        // What a small window has no room for scrolls; the buttons stay.
        let room = ui.ctx().content_rect().max.y - ui.cursor().min.y - sizes::DIALOG_CHROME;
        let focus = self.focus.take();
        let count = self.draft.rules.len();
        let mut change = None;
        ui.add_space(sizes::GROUP_GAP - ui.spacing().item_spacing.y);
        ScrollArea::vertical()
            .max_height(room.max(sizes::CONTROL_HEIGHT))
            .min_scrolled_height(sizes::CONTROL_HEIGHT)
            .show(ui, |ui| {
                // The rules are rows of a list, 8 apart.
                ui.spacing_mut().item_spacing.y = sizes::GAP;
                for (index, rule) in self.draft.rules.iter_mut().enumerate() {
                    let at = (index, count);
                    let row = draw_rule(ui, palette, at, rule, focus == Some(index));
                    asked.applies |= row.applies;
                    if row.moves_up {
                        change = Some(Change::Up(index));
                    } else if row.moves_down {
                        change = Some(Change::Down(index));
                    } else if row.removes {
                        change = Some(Change::Remove(index));
                    }
                }
            });
        match change {
            Some(Change::Up(index)) => {
                self.draft.move_up(index);
            }
            Some(Change::Down(index)) => {
                self.draft.move_down(index);
            }
            Some(Change::Remove(index)) => {
                self.draft.remove(index);
            }
            None => {}
        }

        ui.add_space(sizes::GAP - ui.spacing().item_spacing.y);
        let can_add = self.draft.rules.len() < logsy_search::MAX_HIGHLIGHT_RULES;
        if ui.add_enabled(can_add, Button::new("Add rule")).clicked() && self.draft.add() {
            self.focus = Some(self.draft.rules.len() - 1);
        }
        let said = if is_applying {
            Some("Checking the rules.")
        } else {
            self.reason.as_deref()
        };
        if let Some(said) = said {
            say_check(ui, said);
        }
        asked
    }
}

/// A change to the order or number of rules, made after they are drawn.
enum Change {
    Up(usize),
    Down(usize),
    Remove(usize),
}
