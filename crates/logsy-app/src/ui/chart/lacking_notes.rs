//! The sources whose choice lacks what their times need to be placed, as a
//! chart with nothing to draw names them: each with what to enter, and the
//! button that opens its setup drawer.

use eframe::egui::{Label, Sense, Ui};
use logsy_model::SourceId;

use super::chart_text::lacking_note;
use crate::ReadingChoiceError;
use crate::ui::Palette;
use crate::ui::focus_mark::follow_focus;

/// Draws a note and a button for each of `lacking`. Returns the source whose
/// drawer the user opens.
pub(in crate::ui) fn draw_lacking<'a>(
    ui: &mut Ui,
    palette: &Palette,
    lacking: impl Iterator<Item = (SourceId, &'a str, ReadingChoiceError)>,
) -> Option<SourceId> {
    let mut opened = None;
    for (source, label, lacks) in lacking {
        ui.horizontal_wrapped(|ui| {
            let text = lacking_note(label, lacks);
            let note = ui.add(Label::new(text.as_str()).sense(Sense::hover()));
            follow_focus(ui, &note, palette);
            let button = match lacks {
                ReadingChoiceError::NoTimeZone => "Choose a time zone…",
                ReadingChoiceError::NoYear => "Enter a year…",
                _ => "Set up…",
            };
            let open = ui.button(button);
            let name = format!("{button} Set up how {} is read", super::safe(label));
            ui.ctx()
                .accesskit_node_builder(open.id, |node| node.set_label(name));
            follow_focus(ui, &open, palette);
            if open.clicked() {
                opened = Some(source);
            }
        });
    }
    opened
}
