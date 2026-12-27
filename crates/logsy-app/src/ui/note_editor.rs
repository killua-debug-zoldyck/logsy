use super::{Palette, focus_mark::mark_focus, sizes};
use crate::{DisplayKind, DisplayText, Workbench};
use eframe::egui::{FontId, ScrollArea, TextBuffer, TextEdit, Ui};

pub(super) fn field_id() -> eframe::egui::Id {
    eframe::egui::Id::unique("bookmark note editor")
}

/// Keep one glyph per input character for cursor and selection offsets.
pub(super) fn safe_editor(text: &str) -> String {
    let display = DisplayText::new(text, 0, usize::MAX);
    let mut safe = String::new();
    for run in display.runs() {
        let part = &text[run.source.clone()];
        if run.kind == DisplayKind::Plain || part == "\n" {
            safe.push_str(part)
        } else {
            safe.push('\u{fffd}')
        }
    }
    safe
}

pub(super) fn draw(ui: &mut Ui, palette: &Palette, workbench: &mut Workbench) -> bool {
    let Some(draft) = workbench.note_draft() else {
        return false;
    };
    let mut apply = false;
    let mut cancel = false;
    let focus = std::mem::take(&mut draft.focus);
    ui.horizontal(|ui| {
        ui.label(format!("Line {}", draft.marked.position().line));
        let button = |ui: &mut Ui, label: &str| {
            let r = ui.button(label);
            mark_focus(ui, &r, palette);
            r
        };
        let back = button(ui, "Cancel");
        if focus && draft.removing {
            back.request_focus();
        }
        cancel = back.clicked();
        if draft.removing {
            ui.label("Delete bookmark and note?");
            apply = button(ui, "Remove both").clicked();
        } else {
            apply = button(ui, "Apply note").clicked();
            if button(ui, "Remove note").clicked() {
                draft.text.clear();
                apply = true;
            }
        }
    });
    if let Some(error) = draft.error {
        ui.label(error.to_string());
    }
    if !draft.removing {
        if focus {
            TextEdit::store_state(ui.ctx(), field_id(), Default::default());
        }
        ScrollArea::vertical().show(ui, |ui| {
            let mut layout = |ui: &Ui, text: &dyn TextBuffer, width: f32| {
                ui.painter().layout(
                    safe_editor(text.as_str()),
                    FontId::monospace(sizes::LOG_TEXT),
                    palette.primary_text,
                    width,
                )
            };
            let field = ui
                .add(
                    TextEdit::multiline(&mut draft.text)
                        .id(field_id())
                        .desired_width(f32::INFINITY)
                        .layouter(&mut layout),
                )
                .accessible_name("Bookmark note");
            if focus {
                field.request_focus();
            }
            mark_focus(ui, &field, palette);
        });
    }
    if apply || cancel {
        workbench.finish_note(apply);
        ui.ctx().request_repaint();
    }
    workbench.note_draft().is_none()
}
