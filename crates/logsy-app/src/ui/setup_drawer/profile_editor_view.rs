//! The profile editor in the drawer: the profile as a form or as its text,
//! the live sample read with it, the table of its fields, and Save as… and
//! Save and apply. Closing it with changes that are not saved asks first.

use std::path::PathBuf;
use std::sync::Arc;

use eframe::egui::accesskit::Live;
use eframe::egui::text::{LayoutJob, TextFormat};
use eframe::egui::{
    Button, FontId, Galley, Id, Key, RichText, ScrollArea, Stroke, TextBuffer, TextEdit, Ui,
};

use super::field_table::draw_field_table;
use super::profile_form_view::{FieldAsked, FormFault, draw_form};
use super::sample_view::SampleView;
use crate::profile_editing::{EditorView, FormPart, ProfileEditor};
use crate::ui::buttons::add_primary;
use crate::ui::choice_row::draw_choice;
use crate::ui::dialog::{DialogFrame, show_framed};
use crate::ui::focus_mark::follow_focus;
use crate::ui::note_editor::safe_editor;
use crate::ui::{Palette, sizes};
use crate::{DisplayText, PreviewStage, ProfileFileStage, Workbench, YourProfile};

/// The editor and what it waits for.
pub(super) struct EditPane {
    editor: ProfileEditor,
    /// Whether "Discard your changes?" is asked.
    asks_discard: bool,
    /// The save that is waited for, and whether the profile is applied
    /// once it is saved.
    saving: Option<(u64, bool)>,
    /// What the last save said.
    said: Option<String>,
    /// Whether the first field takes the keyboard when drawn next.
    takes_focus: bool,
    /// The height the buttons took in the frame before.
    buttons_height: f32,
}

/// What the editor asks the drawer for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum EditDone {
    /// Back to the cards, without the changes.
    Close,
    /// The profile was saved: choose it, and apply it if asked.
    Saved { profile: YourProfile, applies: bool },
}

impl EditPane {
    /// An editor of `text`; `origin` says what it is made from.
    pub(super) fn new(text: String, origin: &str) -> Self {
        Self {
            editor: ProfileEditor::new(text, origin),
            asks_discard: false,
            saving: None,
            said: None,
            takes_focus: true,
            buttons_height: 3.0 * sizes::CONTROL_HEIGHT,
        }
    }

    /// The text the sample reads with.
    pub(super) fn text(&self) -> &str {
        self.editor.text()
    }

    /// Asks to close: `true` if it can close now, else "Discard your
    /// changes?" is asked first.
    pub(super) fn ask_close(&mut self) -> bool {
        if self.editor.is_changed() {
            self.asks_discard = true;
            false
        } else {
            true
        }
    }

    /// Whether "Discard your changes?" is asked.
    pub(super) fn asks_discard(&self) -> bool {
        self.asks_discard
    }

    /// Draws the editor of the file `title` into `ui`, and the sample in it.
    pub(super) fn draw(
        &mut self,
        ui: &mut Ui,
        palette: &Palette,
        workbench: &mut Workbench,
        title: &str,
        sample: &mut SampleView,
        is_utf8: bool,
    ) -> Option<EditDone> {
        let mut done = self.take_save(workbench);
        let fault = fault_of(workbench);
        // What a small window has no room for scrolls, the heading too; the
        // buttons below keep the room they took in the frame before, however
        // many rows they wrap to. They are drawn after it, so that Tab
        // reaches them last.
        let room = ui.available_height() - self.buttons_height;
        ScrollArea::vertical()
            .id_salt("profile editor")
            .max_height(room.max(sizes::CONTROL_HEIGHT))
            .auto_shrink([false, true])
            .show(ui, |ui| {
                if self.draw_heading(ui, palette, title) {
                    done = Some(EditDone::Close);
                }
                self.draw_profile(ui, palette, fault.as_ref());
                ui.separator();
                ui.label(RichText::new("Your file, as this profile reads it").heading());
                sample.draw(ui, palette, workbench, is_utf8);
                if let Some(PreviewStage::Ready(report)) =
                    workbench.preview_state().map(|preview| &preview.stage)
                {
                    draw_field_table(ui, palette, report);
                }
                ui.weak("Saving writes a new file; an existing one is never replaced.");
            });
        let top = ui.cursor().min.y;
        if let Some(asked) = self.draw_save(ui, palette, workbench, fault.is_some()) {
            done = Some(asked);
        }
        let height = ui.cursor().min.y - top + ui.spacing().item_spacing.y;
        if (height - self.buttons_height).abs() > 0.5 {
            self.buttons_height = height;
            ui.ctx().request_repaint();
        }
        if self.asks_discard {
            done = self.draw_discard(ui, palette).or(done);
        }
        done
    }

    /// Close, the heading and the choice of view. Returns whether Close
    /// closes the editor.
    fn draw_heading(&mut self, ui: &mut Ui, palette: &Palette, title: &str) -> bool {
        let mut closes = false;
        ui.horizontal_wrapped(|ui| {
            let close = ui.button("Close");
            let name = format!("Close the profile editor of {title}");
            ui.ctx()
                .accesskit_node_builder(close.id, |node| node.set_label(name));
            follow_focus(ui, &close, palette);
            closes = close.clicked() && self.ask_close();
            let origin = safe(self.editor.origin());
            ui.label(RichText::new(format!("New profile, {origin}, for {title}")).heading());
        });
        ui.label("Saved as a file of your own; the built-in profiles stay as they are.");
        let view = self.editor.view();
        ui.horizontal_wrapped(|ui| {
            let options = [
                (EditorView::Form, "Form".to_owned()),
                (EditorView::Text, "Text".to_owned()),
            ];
            match draw_choice(ui, palette, "Show:", options, view) {
                Some(EditorView::Form) => self.editor.show_form(),
                Some(EditorView::Text) => self.editor.show_text(),
                None => {}
            }
        });
        closes
    }

    fn draw_profile(&mut self, ui: &mut Ui, palette: &Palette, fault: Option<&Fault>) {
        let focus = std::mem::take(&mut self.takes_focus);
        let form_fault = fault.map(|fault| FormFault {
            part: FormPart::of_key(&fault.key),
            why: &fault.why,
        });
        let mut asked = None;
        self.editor
            .edit_form(|form| asked = draw_form(ui, palette, form, form_fault.as_ref(), focus));
        match asked {
            Some(FieldAsked::Add) => self.editor.add_field(),
            Some(FieldAsked::Remove(index)) => self.editor.remove_field(index),
            None => {}
        }
        if let Some(why) = self.editor.form_problem() {
            said(ui, &safe(why));
        }
        let Some(text) = self.editor.text_mut() else {
            return;
        };
        let line = fault.and_then(|fault| fault.line);
        if let (Some(fault), Some(line)) = (fault, line) {
            said(ui, &format!("Line {line} is underlined: {}", fault.why));
        }
        let mut layout = |ui: &Ui, text: &dyn TextBuffer, width: f32| -> Arc<Galley> {
            let job = text_job(text.as_str(), line, palette, width);
            ui.painter().layout_job(job)
        };
        let edit = TextEdit::multiline(text)
            .id(Id::unique("profile text"))
            .desired_width(f32::INFINITY)
            .desired_rows(12)
            .layouter(&mut layout);
        let response = ui.add(edit).accessible_name("The profile as text");
        if focus {
            response.request_focus();
        }
        follow_focus(ui, &response, palette);
    }

    /// The path of the new file, Save as…, Save and apply, Cancel, and why
    /// saving cannot be done or what it did.
    fn draw_save(
        &mut self,
        ui: &mut Ui,
        palette: &Palette,
        workbench: &mut Workbench,
        has_fault: bool,
    ) -> Option<EditDone> {
        let mut done = None;
        let path = self.editor.path.trim().trim_matches('"').to_owned();
        let reason = if has_fault {
            Some("Correct the mistake to save.")
        } else if path.is_empty() {
            Some("Type the path of the new file to save.")
        } else {
            None
        };
        let saving = self.saving.is_some();
        let mut asked = None;
        ui.horizontal_wrapped(|ui| {
            let field = TextEdit::singleline(&mut self.editor.path)
                .id(Id::unique("profile save path"))
                .hint_text("Path of the new profile file")
                .desired_width(sizes::PATH_FIELD);
            let response = ui
                .add(field)
                .accessible_name("Path of the new profile file");
            follow_focus(ui, &response, palette);
            let entered = response.lost_focus() && ui.input(|input| input.key_pressed(Key::Enter));
            let can = reason.is_none() && !saving;
            for (text, applies) in [("Save as…", false), ("Save and apply", true)] {
                let button = if applies {
                    add_primary(ui, palette, can, text)
                } else {
                    ui.add_enabled(can, Button::new(text))
                };
                let mut name = format!("{text} a new profile file");
                if let Some(reason) = reason {
                    name = format!("{name}. {reason}");
                }
                ui.ctx()
                    .accesskit_node_builder(button.id, |node| node.set_label(name));
                follow_focus(ui, &button, palette);
                if can && (button.clicked() || (entered && !applies)) {
                    asked = Some(applies);
                }
            }
            let cancel = ui.button("Cancel");
            follow_focus(ui, &cancel, palette);
            if cancel.clicked() && self.ask_close() {
                done = Some(EditDone::Close);
            }
        });
        if let Some(applies) = asked {
            workbench.save_profile_file(PathBuf::from(&path), self.editor.text().to_owned());
            let request = workbench.profile_file().map(|status| status.request);
            self.saving = request.map(|request| (request, applies));
            self.said = Some("Saving…".to_owned());
            ui.ctx().request_repaint();
        }
        if let Some(line) = self.said.as_deref().or(reason) {
            let label = ui.label(line);
            ui.ctx()
                .accesskit_node_builder(label.id, |node| node.set_live(Live::Polite));
        }
        done
    }

    /// Takes the answer of the save that is waited for.
    fn take_save(&mut self, workbench: &Workbench) -> Option<EditDone> {
        let (request, applies) = self.saving?;
        let status = workbench
            .profile_file()
            .filter(|status| status.request == request);
        let Some(status) = status else {
            // Another load or save took its place.
            self.saving = None;
            self.said = None;
            return None;
        };
        match &status.stage {
            ProfileFileStage::Working => None,
            ProfileFileStage::Saved(profile) => {
                self.saving = None;
                self.editor.saved(&profile.text);
                let path = safe(&status.path.display().to_string());
                self.said = Some(format!("Saved to {path}."));
                Some(EditDone::Saved {
                    profile: profile.clone(),
                    applies,
                })
            }
            ProfileFileStage::Failed(why) => {
                self.saving = None;
                self.said = Some(why.clone());
                None
            }
            ProfileFileStage::Loaded(_) => {
                self.saving = None;
                None
            }
        }
    }

    /// "Discard your changes to this profile?" Escape keeps editing.
    fn draw_discard(&mut self, ui: &Ui, palette: &Palette) -> Option<EditDone> {
        let mut done = None;
        let frame = DialogFrame {
            title: "Unsaved changes",
            purpose: "Discard your changes to this profile? They are not saved.",
            width: sizes::DIALOG,
        };
        let modal = show_framed(
            ui,
            palette,
            frame,
            |_| false,
            |ui, keeps| {
                let discard = ui.button("Discard changes");
                follow_focus(ui, &discard, palette);
                let keep = ui.button("Keep editing");
                follow_focus(ui, &keep, palette);
                if !discard.has_focus() && !keep.has_focus() {
                    keep.request_focus();
                }
                if discard.clicked() {
                    done = Some(EditDone::Close);
                }
                *keeps = keep.clicked();
            },
        );
        if modal.inner || modal.should_close() || done.is_some() {
            self.asks_discard = false;
            ui.ctx().request_repaint();
        }
        done
    }
}

/// What is wrong in the profile's text, as the last preview said.
struct Fault {
    key: String,
    line: Option<usize>,
    why: String,
}

fn fault_of(workbench: &Workbench) -> Option<Fault> {
    let preview = workbench.preview_state()?;
    let fault = preview.fault.as_ref()?;
    let PreviewStage::Failed(why) = &preview.stage else {
        return None;
    };
    Some(Fault {
        key: fault.key.clone(),
        line: fault.at.map(|at| at.line),
        why: safe(why),
    })
}

/// The text laid out, line `fault` underlined.
fn text_job(text: &str, fault: Option<usize>, palette: &Palette, width: f32) -> LayoutJob {
    let safe = safe_editor(text);
    let font = FontId::monospace(sizes::INTERFACE_TEXT);
    let plain = TextFormat::simple(font, palette.primary_text);
    let mut marked = plain.clone();
    marked.underline = Stroke::new(sizes::FOCUS_LINE, palette.accent);
    let mut job = LayoutJob::default();
    job.wrap.max_width = width;
    for (index, line) in safe.split_inclusive('\n').enumerate() {
        let format = if fault == Some(index + 1) {
            &marked
        } else {
            &plain
        };
        job.append(line, 0.0, format.clone());
    }
    if safe.is_empty() {
        job.append("", 0.0, plain);
    }
    job
}

/// A line that screen readers say when it changes.
fn said(ui: &mut Ui, text: &str) {
    let label = ui.label(text);
    ui.ctx()
        .accesskit_node_builder(label.id, |node| node.set_live(Live::Polite));
}

/// Names, paths and errors can quote the profile's text.
fn safe(text: &str) -> String {
    DisplayText::new(&text.replace('\n', " "), 0, 400)
        .text()
        .to_owned()
}
