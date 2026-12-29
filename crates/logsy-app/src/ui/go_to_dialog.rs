use eframe::egui::{Id, TextEdit, Ui};

use super::dialog::{DialogFrame, say_check, show_framed};
use super::entered::is_entered;
use super::focus_mark::{follow_focus, mark_focus};
use super::number_text::whole_number;
use super::{Palette, sizes};
use crate::ui::buttons::add_primary;
use crate::ui::check_marks::radio_value;
use crate::{GoTo, Workbench};

/// Asks for a line or a byte offset, and stays open until the view is there.
#[derive(Default)]
pub(super) struct GoToDialog {
    is_open: bool,
    text: String,
    by_offset: bool,
    is_looking: bool,
    /// Why the view did not go there.
    reason: Option<String>,
    takes_focus: bool,
}

impl GoToDialog {
    pub(super) fn open(&mut self) {
        *self = Self {
            is_open: true,
            takes_focus: true,
            by_offset: self.by_offset,
            ..Self::default()
        };
    }

    /// Draws the dialog, if it is open, and starts the search.
    pub(super) fn draw(&mut self, ui: &Ui, palette: &Palette, workbench: &mut Workbench) {
        if !self.is_open {
            return;
        }
        match workbench.take_went() {
            Some(Ok(())) => {
                self.is_open = false;
                return;
            }
            Some(Err(reason)) => {
                self.is_looking = false;
                self.reason = Some(reason);
                self.takes_focus = true;
            }
            None => {}
        }
        let frame = DialogFrame {
            title: "Go to",
            purpose: "Shows a line or a byte offset of the log.",
            width: sizes::DIALOG,
        };
        let modal = show_framed(
            ui,
            palette,
            frame,
            |ui| self.draw_field(ui, palette),
            |ui, asked| {
                let go = add_primary(ui, palette, true, "Go");
                mark_focus(ui, &go, palette);
                let cancel = ui.button("Cancel");
                mark_focus(ui, &cancel, palette);
                asked.cancel = cancel.clicked();
                asked.go |= go.clicked();
            },
        );
        if modal.inner.go {
            if let Some(wanted) = self.wanted() {
                self.reason = None;
                self.is_looking = true;
                workbench.go_to(wanted);
            }
            // A refusal is there at once.
            ui.ctx().request_repaint();
        }
        if modal.inner.cancel || modal.should_close() {
            workbench.cancel_go_to();
            self.is_open = false;
        }
    }

    /// Draws the field first, which is what the dialog is for, then what
    /// its number counts, then what is wrong: one part, 4 apart.
    fn draw_field(&mut self, ui: &mut Ui, palette: &Palette) -> Asked {
        super::form::part(ui, |ui| {
            let hint = if self.by_offset {
                "Byte offset, from 0"
            } else {
                "Line number, from 1"
            };
            let field = TextEdit::singleline(&mut self.text)
                .id(Id::unique("place to go to"))
                .hint_text(hint)
                .desired_width(f32::INFINITY);
            let response = ui.add(field).accessible_name(hint);
            follow_focus(ui, &response, palette);
            if std::mem::take(&mut self.takes_focus) {
                response.request_focus();
            }
            ui.horizontal(|ui| {
                radio_value(ui, palette, &mut self.by_offset, false, "Line");
                radio_value(ui, palette, &mut self.by_offset, true, "Byte offset");
            });
            if self.is_looking {
                ui.label("Looking for it.");
            } else if let Some(reason) = &self.reason {
                say_check(ui, reason);
            }
            Asked {
                go: is_entered(ui, &response),
                cancel: false,
            }
        })
    }

    /// Where to go, or why it is not a place.
    fn wanted(&mut self) -> Option<GoTo> {
        match whole_number(&self.text) {
            Some(number) if self.by_offset => Some(GoTo::Offset(number)),
            Some(number) => Some(GoTo::Line(number)),
            None => {
                self.reason = Some("Enter a whole number.".to_owned());
                self.takes_focus = true;
                None
            }
        }
    }
}

struct Asked {
    go: bool,
    cancel: bool,
}
