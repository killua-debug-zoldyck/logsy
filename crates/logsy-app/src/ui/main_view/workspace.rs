use eframe::egui::{Key, Label, TextEdit, Ui};

use super::{Action, Palette, sizes};
use crate::ui::buttons::add_primary;
use crate::ui::dialog::{DialogFrame, show_framed};
use crate::ui::focus_mark::mark_focus;
use crate::ui::form::{form, row as form_row};
use crate::ui::path_field::browse_button;
use crate::ui::picker::{self, PickFor};
use crate::{DisplayText, Workbench};
use logsy_platform::{PickKind, PickRequest};

#[derive(Default)]
pub(super) struct WorkspaceBar {
    field: Option<Action>,
    path: String,
    focus: bool,
    closing: bool,
    discard_confirmed: bool,
}

impl WorkspaceBar {
    /// Stops a close while bookmark notes are not saved, and asks: keep
    /// editing, discard and close, or, with a named workspace, save it and
    /// close once it is written. A save that fails or is cancelled keeps
    /// Logsy open, and the notice says why.
    pub(super) fn guard_close(&mut self, ui: &Ui, palette: &Palette, workbench: &mut Workbench) {
        use eframe::egui::ViewportCommand;
        if workbench.take_close_after_save() == Some(true) {
            self.discard_confirmed = true;
            ui.ctx().send_viewport_cmd(ViewportCommand::Close);
        }
        if ui.input(|i| i.viewport().close_requested())
            && !std::mem::take(&mut self.discard_confirmed)
            && workbench.unsaved_notes()
        {
            ui.ctx().send_viewport_cmd(ViewportCommand::CancelClose);
            self.closing = true;
        }
        if !self.closing {
            return;
        }
        let frame = DialogFrame {
            title: "Unsaved bookmark notes",
            purpose: "Bookmark notes have unsaved changes. Closing Logsy loses them.",
            width: sizes::FOLDER_DIALOG,
        };
        let named = workbench.current_workspace().is_some();
        let dialog = show_framed(
            ui,
            palette,
            frame,
            |ui| {
                let text = if named {
                    "Save the workspace to keep them, or keep editing to choose later."
                } else {
                    "Keep editing to save the workspace before closing."
                };
                ui.label(text);
                Guard::Waits
            },
            |ui, chosen| {
                if named && button(ui, palette, "Save workspace and close") {
                    *chosen = Guard::Saves;
                }
                if button(ui, palette, "Keep editing") {
                    *chosen = Guard::Keeps;
                }
                if button(ui, palette, "Discard and close") {
                    *chosen = Guard::Discards;
                }
            },
        );
        match dialog.inner {
            Guard::Waits if dialog.should_close() => self.closing = false,
            Guard::Waits => {}
            Guard::Keeps => self.closing = false,
            Guard::Discards => {
                self.closing = false;
                self.discard_confirmed = true;
                ui.ctx().send_viewport_cmd(ViewportCommand::Close);
            }
            Guard::Saves => {
                self.closing = false;
                workbench.save_and_close();
                ui.ctx().request_repaint();
            }
        }
    }

    /// Whether the row of tabs has to be shown for the workspace, even with
    /// no tab open.
    pub(super) fn has_row(&self, workbench: &Workbench) -> bool {
        workbench.current_workspace().is_some() || is_busy(workbench)
    }

    /// Does what the workspace commands of the menu or their keys ask. None
    /// can while the workspace file is busy or waits for an answer.
    pub(super) fn act(&mut self, ui: &Ui, actions: &[Action], workbench: &mut Workbench) {
        if is_busy(workbench) {
            return;
        }
        for action in [Action::OpenWorkspace, Action::SaveAs, Action::SaveWorkspace] {
            if !actions.contains(&action) {
                continue;
            }
            self.path.clear();
            let action = if action == Action::SaveWorkspace
                && workbench.current_workspace().is_none()
                && workbench.unsaved_notes()
            {
                Action::SaveAs
            } else {
                action
            };
            if action == Action::SaveWorkspace {
                self.field = None;
                workbench.save_workspace();
                ui.ctx().request_repaint();
                return;
            }
            self.field = Some(action);
            self.focus = true;
        }
    }

    /// Draws the name of the workspace and what is being done with its file,
    /// with the answers it waits for.
    pub(super) fn draw_status(
        &mut self,
        ui: &mut Ui,
        palette: &Palette,
        workbench: &mut Workbench,
    ) {
        if let Some(path) = workbench.current_workspace() {
            let name = path
                .file_name()
                .unwrap_or(path.as_os_str())
                .to_string_lossy();
            let name = DisplayText::new(&name, 0, usize::MAX);
            let path = DisplayText::new(&path.to_string_lossy(), 0, usize::MAX);
            ui.add_sized(
                [sizes::LIST_NAME, sizes::CONTROL_HEIGHT],
                Label::new(format!("Workspace · {}", name.text())).truncate(),
            )
            .on_hover_text(path.text());
        }
        if workbench.needs_empty_confirmation() {
            ui.label("Remove all saved sources and bookmarks?");
            if button(ui, palette, "Cancel") {
                workbench.cancel_workspace();
            } else if button(ui, palette, "Save empty workspace") {
                workbench.confirm_empty_save();
            }
        } else if workbench.can_cancel_save() {
            ui.label("Reading source and bookmark evidence…");
            if button(ui, palette, "Cancel save") {
                workbench.cancel_workspace();
            }
        } else if workbench.workspace_busy() {
            ui.label("Accessing workspace file…");
        } else if workbench.workspace_preview().is_some() {
            ui.label("Review the workspace paths before opening sources.");
        }
    }

    /// Draws the dialog that asks for the workspace file to save to or to
    /// open, while one of them is asked for.
    pub(super) fn draw_path(&mut self, ui: &Ui, palette: &Palette, workbench: &mut Workbench) {
        let Some(action) = self.field else { return };
        let new = action == Action::SaveAs;
        let pick_for = if new {
            PickFor::SaveWorkspace
        } else {
            PickFor::OpenWorkspace
        };
        // A file chosen in the picker is saved to or opened at once.
        let mut picked = None;
        let mut browse_focus = false;
        match picker::answer(ui, pick_for) {
            Some(Some(path)) => picked = Some(path),
            Some(None) => browse_focus = true,
            None => {}
        }
        let (title, purpose, name, button) = if new {
            (
                "Save as new workspace",
                "Keeps the open files, their bookmarks and notes in one file, to open later.",
                "New workspace path",
                "Save",
            )
        } else {
            (
                "Open workspace",
                "Opens the files of a saved workspace, with their bookmarks and notes.",
                "Workspace path",
                "Open",
            )
        };
        let frame = DialogFrame {
            title,
            purpose,
            width: sizes::FOLDER_DIALOG,
        };
        let path = &mut self.path;
        let takes_focus = std::mem::take(&mut self.focus);
        let modal = show_framed(
            ui,
            palette,
            frame,
            |ui| {
                form(ui, "workspace path", &[FILE], |ui, shape| {
                    form_row(ui, FILE, |ui| {
                        let width = shape.control - sizes::BROWSE_BUTTON - sizes::GAP;
                        let row = ui.horizontal(|ui| {
                            let field = TextEdit::singleline(&mut *path)
                                .hint_text("Such as C:\\cases\\payments.logsy")
                                .desired_width(width);
                            let field = ui.add(field).accessible_name(name);
                            let browse = browse_button(ui, palette, BROWSE_NAME[usize::from(new)]);
                            if browse_focus {
                                browse.request_focus();
                            }
                            if browse.clicked() {
                                let typed = path.trim().trim_matches('"');
                                let kind = if new {
                                    PickKind::NewFile {
                                        kind_name: "Logsy workspace".to_owned(),
                                        extension: "logsy".to_owned(),
                                    }
                                } else {
                                    PickKind::File
                                };
                                let request = PickRequest {
                                    kind,
                                    title: title.to_owned(),
                                    start: (!typed.is_empty()).then(|| typed.into()),
                                };
                                picker::ask(ui, pick_for, request);
                            }
                            field
                        });
                        let field = row.inner;
                        if takes_focus {
                            field.request_focus();
                        }
                        mark_focus(ui, &field, palette);
                        let entered =
                            field.lost_focus() && ui.input(|input| input.key_pressed(Key::Enter));
                        (entered, false, field)
                    })
                })
            },
            |ui, asked| {
                let submit = add_primary(ui, palette, true, button);
                mark_focus(ui, &submit, palette);
                asked.0 |= submit.clicked();
                let cancel = ui.button("Cancel");
                mark_focus(ui, &cancel, palette);
                asked.1 = cancel.clicked();
            },
        );
        let closes = modal.should_close();
        let (asks, cancels, field) = modal.inner;
        if let Some(path) = picked {
            if new {
                workbench.save_workspace_as(path);
            } else {
                workbench.open_workspace(path);
            }
            self.field = None;
        } else if cancels || closes {
            self.field = None;
        } else if asks {
            let path = self.path.trim().trim_matches('"');
            if path.is_empty() {
                field.request_focus();
                return;
            }
            if new {
                workbench.save_workspace_as(path.into());
            } else {
                workbench.open_workspace(path.into());
            }
            self.field = None;
        }
        if self.field.is_none() {
            ui.ctx().request_repaint();
        }
    }
}

/// The label of the field for the workspace file.
const FILE: &str = "File";
/// What Browse… picks, for screen readers: a workspace to open, a new one.
const BROWSE_NAME: [&str; 2] = [
    "Browse for a workspace to open",
    "Browse for a new workspace file",
];

/// What the user chose when closing with unsaved notes.
enum Guard {
    Waits,
    Keeps,
    Discards,
    Saves,
}

fn button(ui: &mut Ui, palette: &Palette, name: &str) -> bool {
    let response = ui.button(name);
    mark_focus(ui, &response, palette);
    response.clicked()
}

/// Whether the workspace file is being read or written, or a choice about it
/// waits for the user.
pub(super) fn is_busy(workbench: &Workbench) -> bool {
    workbench.needs_empty_confirmation()
        || workbench.can_cancel_save()
        || workbench.workspace_busy()
        || workbench.workspace_preview().is_some()
}
