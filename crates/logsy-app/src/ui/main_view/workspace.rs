use eframe::egui::{Key, Label, TextEdit, Ui};

use super::{Action, Palette, sizes};
use crate::ui::buttons::add_primary;
use crate::ui::dialog::{DialogFrame, show_framed};
use crate::ui::focus_mark::mark_focus;
use crate::{DisplayText, Workbench};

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
        self.field.is_some() || workbench.current_workspace().is_some() || is_busy(workbench)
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

    pub(super) fn draw_path(&mut self, ui: &mut Ui, palette: &Palette, workbench: &mut Workbench) {
        let Some(action) = self.field else { return };
        ui.horizontal_wrapped(|ui| {
            let new = action == Action::SaveAs;
            let name = if new {
                "New workspace path"
            } else {
                "Workspace path"
            };
            ui.label(name);
            let field = ui
                .add(TextEdit::singleline(&mut self.path).desired_width(sizes::PATH_FIELD))
                .accessible_name(name);
            if std::mem::take(&mut self.focus) {
                field.request_focus();
            }
            mark_focus(ui, &field, palette);
            let entered = field.lost_focus() && ui.input(|input| input.key_pressed(Key::Enter));
            let text = if new { "Create" } else { "Review paths" };
            let submit = add_primary(ui, palette, true, text);
            mark_focus(ui, &submit, palette);
            let cancel = ui.button("Cancel");
            mark_focus(ui, &cancel, palette);
            if cancel.clicked() || ui.input(|i| i.key_pressed(Key::Escape)) {
                self.field = None;
            } else if entered || submit.clicked() {
                let path = self.path.trim().trim_matches('"');
                if path.is_empty() {
                    field.request_focus();
                    return;
                }
                if new {
                    workbench.save_workspace_as(path.into())
                } else {
                    workbench.open_workspace(path.into())
                }
                self.field = None;
            }
            if self.field.is_none() {
                ui.ctx().request_repaint();
            }
        });
    }
}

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
