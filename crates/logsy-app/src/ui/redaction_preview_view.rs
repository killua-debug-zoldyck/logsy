//! The preview of a redacted export in the evidence dialog: its
//! button, what it found and the spans it lists.

use eframe::egui::accesskit::Live;
use eframe::egui::{Align, Button, Label, ScrollArea, TextStyle, Ui};

use super::evidence_text::{preview_text, span_text};
use super::focus_mark::follow_focus;
use super::{Palette, sizes};
use crate::{RedactionDraft, RedactionStage, Workbench};

/// What the user asked of the preview.
#[derive(Default)]
pub(super) struct PreviewAsked {
    pub(super) previews: bool,
    pub(super) cancels: bool,
    /// Whether what the preview found was scrolled into view.
    pub(super) revealed: bool,
}

/// Draws the button and the last preview of `draft`. `can_preview` says
/// whether a preview may start now; `reveal`, whether what an ended preview
/// found is to be scrolled into view, as after the user asked for it.
pub(super) fn draw_preview(
    ui: &mut Ui,
    palette: &Palette,
    workbench: &Workbench,
    draft: &RedactionDraft,
    (can_preview, reveal): (bool, bool),
) -> PreviewAsked {
    let mut asked = PreviewAsked::default();
    let preview = workbench.redaction_preview();
    let previewing = preview.is_some_and(|one| one.stage() == &RedactionStage::Previewing);
    let button = if previewing {
        ui.add(Button::new("Cancel the preview"))
    } else {
        ui.add_enabled(can_preview, Button::new("Preview"))
    };
    follow_focus(ui, &button, palette);
    if button.clicked() {
        asked.cancels = previewing;
        asked.previews = !previewing;
    }
    let Some(preview) = preview else {
        ui.label("Preview lists every span that will be replaced before anything is written.");
        return asked;
    };
    let is_current = workbench.is_redaction_previewed(draft);
    let said = ui.label(preview_text(preview.stage(), is_current));
    ui.ctx()
        .accesskit_node_builder(said.id, |node| node.set_live(Live::Polite));
    if reveal && !previewing {
        // In a small window it is below what is in view.
        said.scroll_to_me(Some(Align::TOP));
        asked.revealed = true;
    }
    let RedactionStage::Previewed { spans, .. } = preview.stage() else {
        return asked;
    };
    if !is_current || spans.is_empty() {
        return asked;
    }
    let session = workbench.session();
    let file = |source| session.source(source).map_or("", |one| one.label());
    let row = ui.text_style_height(&TextStyle::Body);
    ScrollArea::vertical()
        .id_salt("previewed spans")
        .max_height(sizes::PREVIEWED_SPANS)
        .auto_shrink([false, true])
        .show_rows(ui, row, spans.len(), |ui, shown| {
            for span in &spans[shown] {
                // One line each, as the rows are counted.
                ui.add(Label::new(span_text(span, file(span.source))).truncate());
            }
        });
    asked
}
