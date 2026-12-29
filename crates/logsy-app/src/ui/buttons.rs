//! The look of the one action that finishes what a panel or dialog is for,
//! such as Apply, Go or Open (UI polish P3). At most one per place, often
//! none; every other button keeps egui's look from the tokens.

use eframe::egui::{Button, Response, RichText, StrokeKind, Ui};

use super::{Palette, sizes};

/// Adds the primary button `text`, which works only if `enabled`: filled
/// with the accent, its text in Background (8.07:1 in Neutral violet; in a
/// contrast theme the hyperlink colour and the window colour, the pair the
/// theme gives links).
///
/// The usual focus line is the accent, which cannot be seen on the accent:
/// a primary button with the keyboard also has a ring in Background just
/// inside its edge.
pub(super) fn add_primary(ui: &mut Ui, palette: &Palette, enabled: bool, text: &str) -> Response {
    let button = Button::new(RichText::new(text).color(palette.background)).fill(palette.accent);
    let response = ui.add_enabled(enabled, button);
    if response.has_focus() {
        ui.painter().rect_stroke(
            response.rect.shrink(sizes::FOCUS_LINE),
            sizes::CORNER_RADIUS,
            (sizes::FOCUS_LINE, palette.background),
            StrokeKind::Inside,
        );
    }
    response
}
