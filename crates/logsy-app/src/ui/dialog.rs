use eframe::egui::accesskit::Live;
use eframe::egui::{Id, Modal, ModalResponse, RichText, ScrollArea, Ui, UiKind};

use super::{Palette, sizes};

/// How much a dialog covers what is behind it.
const BEHIND: f32 = 0.5;

/// Whether a dialog was on screen in the last frame, whichever it is. Nothing
/// behind it may be acted on.
pub(super) fn is_open(ui: &Ui) -> bool {
    let modal = ui.ctx().memory(|memory| memory.top_modal_layer());
    modal.is_some()
}

/// Draws a dialog that has to be answered before anything else. `name` is what
/// screen readers call it; it also tells it from other dialogs.
pub(super) fn show_dialog<R>(
    ui: &Ui,
    palette: &Palette,
    name: &str,
    width: f32,
    content: impl FnOnce(&mut Ui) -> R,
) -> ModalResponse<R> {
    // Black dims the log behind; in a contrast theme its own background.
    let behind = palette
        .shadow
        .unwrap_or(palette.background)
        .gamma_multiply(BEHIND);
    let modal = Modal::new(Id::unique(("dialog", name))).backdrop_color(behind);
    modal.show(ui.ctx(), |ui| {
        // No wider than a small window has room for.
        let room = ui.ctx().content_rect().width() - 6.0 * sizes::SPACE;
        ui.set_width(width.min(room));
        name_dialog(ui, name);
        content(ui)
    })
}

/// What a dialog in the shared frame is.
#[derive(Clone, Copy)]
pub(super) struct DialogFrame<'a> {
    /// Its title, which screen readers say too.
    pub(super) title: &'a str,
    /// What it does, in one line under the title.
    pub(super) purpose: &'a str,
    pub(super) width: f32,
}

/// Draws a dialog in the frame that every dialog shares: its title, what it
/// does, `body` with its fields, and `footer`, whose buttons stand at the
/// bottom right in the order they are added, which is the order of Tab.
pub(super) fn show_framed<R>(
    ui: &Ui,
    palette: &Palette,
    frame: DialogFrame<'_>,
    body: impl FnOnce(&mut Ui) -> R,
    footer: impl FnOnce(&mut Ui, &mut R),
) -> ModalResponse<R> {
    show_dialog(ui, palette, frame.title, frame.width, |ui| {
        ui.heading(frame.title);
        ui.label(RichText::new(frame.purpose).color(palette.secondary_text));
        ui.add_space(sizes::SPACE);
        // What a small window has no room for scrolls; the title and the
        // buttons stay.
        let header = ui.cursor().min.y - ui.min_rect().min.y;
        let room = ui.ctx().content_rect().height() - header - sizes::DIALOG_CHROME;
        let mut asked = ScrollArea::vertical()
            .id_salt("body of the dialog")
            .max_height(room.max(sizes::CONTROL_HEIGHT))
            .show(ui, body)
            .inner;
        ui.add_space(sizes::SPACE);
        at_the_right(ui, |ui| footer(ui, &mut asked));
        asked
    })
}

/// Draws `row` at the right of `ui`. egui lays a row out from the left, or
/// from the right in reverse order, which would also reverse Tab; so the row
/// is moved by its width in the last frame.
fn at_the_right(ui: &mut Ui, row: impl FnOnce(&mut Ui)) {
    let id = ui.scope_id().with("width of the footer");
    let width = ui.data(|data| data.get_temp::<f32>(id)).unwrap_or(0.0);
    ui.horizontal(|ui| {
        ui.add_space((ui.available_width() - width).max(0.0));
        let drawn = ui.horizontal(row).response.rect.width();
        if (drawn - width).abs() > 0.5 {
            ui.data_mut(|data| data.insert_temp(id, drawn));
            ui.ctx().request_repaint();
        }
    });
}

/// Says under a field what is wrong with what was entered, or what it
/// gives, and tells screen readers when it changes.
pub(super) fn say_check(ui: &mut Ui, text: &str) {
    let label = ui.label(text);
    ui.ctx()
        .accesskit_node_builder(label.id, |node| node.set_live(Live::Polite));
}

/// Names the dialog that `ui` is in. egui makes it a dialog for screen readers,
/// but knows no name for it.
fn name_dialog(ui: &Ui, name: &str) {
    let mut around = ui.stack().iter();
    if let Some(dialog) = around.find(|stack| stack.kind() == Some(UiKind::Modal)) {
        ui.ctx()
            .accesskit_node_builder(dialog.unique_id, |node| node.set_label(name));
    }
}
