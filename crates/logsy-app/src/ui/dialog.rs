use eframe::egui::accesskit::Live;
use eframe::egui::{
    Align, CornerRadius, FontId, Frame, Id, Layout, Margin, Modal, ModalResponse, RichText,
    ScrollArea, TextStyle, Ui, UiKind, vec2,
};

use super::icons::cross_button;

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
    show_modal(ui, palette, name, width, None, content)
}

/// The modal under every dialog. `frame` replaces egui's popup frame, as the
/// shared frame does to draw its parts edge to edge.
fn show_modal<R>(
    ui: &Ui,
    palette: &Palette,
    name: &str,
    width: f32,
    frame: Option<Frame>,
    content: impl FnOnce(&mut Ui) -> R,
) -> ModalResponse<R> {
    // Black dims the log behind; in a contrast theme its own background.
    let behind = palette
        .shadow
        .unwrap_or(palette.background)
        .gamma_multiply(BEHIND);
    let mut modal = Modal::new(Id::unique(("dialog", name))).backdrop_color(behind);
    if let Some(frame) = frame {
        modal = modal.frame(frame);
    }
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

/// Draws a dialog in the frame that every dialog shares, in three parts
/// that run edge to edge with a line between them (UI polish, "the dialogs
/// have no structure"):
///
/// - the header: the title, a cross that closes it as Escape does, and what
///   it does in one line;
/// - the body: `body` with its fields, which scrolls in a small window;
/// - the footer, on Sidebar: `footer`'s buttons at the bottom right, in the
///   order they are added, which is the order of Tab.
pub(super) fn show_framed<R>(
    ui: &Ui,
    palette: &Palette,
    frame: DialogFrame<'_>,
    body: impl FnOnce(&mut Ui) -> R,
    footer: impl FnOnce(&mut Ui, &mut R),
) -> ModalResponse<R> {
    let outer = Frame::popup(ui.style()).inner_margin(Margin::ZERO);
    show_modal(ui, palette, frame.title, frame.width, Some(outer), |ui| {
        let pad = draw_header(ui, palette, frame);
        // What a small window has no room for scrolls; the header and the
        // footer stay.
        let header = ui.cursor().min.y - ui.min_rect().min.y;
        let room = ui.ctx().content_rect().height() - header - sizes::DIALOG_CHROME;
        // The header and the body are one surface with no line, 12 apart,
        // so that the little a dialog holds is not lost in its frame and
        // the purpose reads with the title (owner, after phase 5).
        let body_pad = Margin {
            top: (sizes::DIALOG_PAD - sizes::DIALOG_GAP) as i8,
            ..pad
        };
        let mut asked = Frame::new()
            .inner_margin(body_pad)
            .show(ui, |ui| {
                ScrollArea::vertical()
                    .id_salt("body of the dialog")
                    .max_height(room.max(sizes::CONTROL_HEIGHT))
                    .show(ui, body)
                    .inner
            })
            .inner;
        part_line(ui, palette);
        let radius = f32::from(sizes::CORNER_RADIUS);
        let bottom = CornerRadius {
            sw: radius as u8,
            se: radius as u8,
            ..CornerRadius::ZERO
        };
        Frame::new()
            .fill(palette.sidebar)
            .corner_radius(bottom)
            .inner_margin(Margin::symmetric(pad.left, sizes::DIALOG_GAP as i8))
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                at_the_right(ui, |ui| footer(ui, &mut asked));
            });
        asked
    })
}

/// A dialog with the header of the shared frame, then `content` as it lays
/// itself out, for dialogs whose buttons belong among their fields (Export
/// evidence, How sources are read).
pub(super) fn show_titled<R>(
    ui: &Ui,
    palette: &Palette,
    frame: DialogFrame<'_>,
    content: impl FnOnce(&mut Ui) -> R,
) -> ModalResponse<R> {
    let outer = Frame::popup(ui.style()).inner_margin(Margin::ZERO);
    show_modal(ui, palette, frame.title, frame.width, Some(outer), |ui| {
        let pad = draw_header(ui, palette, frame);
        let body_pad = Margin {
            top: (sizes::DIALOG_PAD - sizes::DIALOG_GAP) as i8,
            ..pad
        };
        Frame::new().inner_margin(body_pad).show(ui, content).inner
    })
}

/// The header of the shared frame and the line under it: the title, the
/// cross that closes the dialog as Escape does, and what it does. Returns
/// the room inside each part.
fn draw_header(ui: &mut Ui, palette: &Palette, frame: DialogFrame<'_>) -> Margin {
    // One rhythm in every dialog: 8 between things, across and down, and
    // 12 around each part; 8 around them in a short window, which keeps its
    // room for the fields (#77).
    ui.spacing_mut().item_spacing = vec2(sizes::DIALOG_GAP, sizes::DIALOG_GAP);
    let short = ui.ctx().content_rect().height() < sizes::ROOMY_DIALOG_WINDOW;
    let pad = Margin::same(if short {
        sizes::DIALOG_GAP
    } else {
        sizes::DIALOG_PAD
    } as i8);
    // The body goes on under the purpose by the dialog's gap, as one part.
    let header_pad = Margin { bottom: 0, ..pad };
    Frame::new().inner_margin(header_pad).show(ui, |ui| {
        ui.horizontal(|ui| {
            // Larger than everything in the dialog, so the title reads
            // first (owner, after D3).
            let family = ui.style().text_styles[&TextStyle::Heading].family.clone();
            let title = RichText::new(frame.title).font(FontId::new(sizes::DIALOG_TITLE, family));
            ui.label(title);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if cross_button(ui, palette, &format!("Close {}", frame.title)).clicked() {
                    ui.close();
                }
            });
        });
        // A short window has no line to spare for it; screen readers are
        // told it either way, as the dialog's description.
        if !short {
            ui.label(RichText::new(frame.purpose).color(palette.secondary_text));
        }
    });
    describe_dialog(ui, frame.purpose);
    pad
}

/// The line between two parts of the shared frame, from edge to edge.
fn part_line(ui: &mut Ui, palette: &Palette) {
    let (rect, _) = ui.allocate_exact_size(
        eframe::egui::vec2(ui.available_width(), sizes::THIN_LINE),
        eframe::egui::Sense::hover(),
    );
    ui.painter().hline(
        rect.x_range(),
        rect.center().y,
        (sizes::THIN_LINE, palette.border),
    );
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

/// Gives the dialog that `ui` is in the description `purpose`.
fn describe_dialog(ui: &Ui, purpose: &str) {
    let mut around = ui.stack().iter();
    if let Some(dialog) = around.find(|stack| stack.kind() == Some(UiKind::Modal)) {
        ui.ctx()
            .accesskit_node_builder(dialog.unique_id, |node| node.set_description(purpose));
    }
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
