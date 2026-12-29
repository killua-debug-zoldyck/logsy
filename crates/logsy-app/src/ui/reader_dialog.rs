use std::ops::RangeInclusive;

use eframe::egui::{ComboBox, FontId, Frame, Label, Margin, RichText, Slider, Ui};

use super::dialog::{DialogFrame, show_framed};
use super::focus_mark::{mark_focus, name_control};
use super::form::{form, row};
use super::{Palette, ReaderSettings, sizes};
use crate::ui::check_marks::check_box;

/// The name of the dialog, of its button and of its shortcut's action.
pub(super) const READER_SETTINGS: &str = "Reader settings";

/// The log fonts that can be chosen, and the one log text is drawn in.
pub(super) struct LogFonts {
    /// The installed monospaced fonts Logsy knows, in its order.
    pub(super) installed: Vec<&'static str>,
    /// The font that is loaded.
    pub(super) current: &'static str,
}

/// Sets how log text is drawn: its font, size, line spacing and wrapping
///. Each change applies at once; Close or Escape ends it.
#[derive(Default)]
pub(super) struct ReaderDialog {
    is_open: bool,
    takes_focus: bool,
}

impl ReaderDialog {
    pub(super) fn open(&mut self) {
        self.is_open = true;
        self.takes_focus = true;
    }

    /// Draws the dialog, if it is open, and applies its changes to `reader`.
    /// Returns the font chosen in this frame, which has to be loaded.
    pub(super) fn draw(
        &mut self,
        ui: &Ui,
        palette: &Palette,
        reader: &mut ReaderSettings,
        fonts: &LogFonts,
    ) -> Option<&'static str> {
        if !self.is_open {
            return None;
        }
        let frame = DialogFrame {
            title: READER_SETTINGS,
            purpose: "How log text looks, in every log. Kept for next time.",
            // Room for the sample's short line whole.
            width: sizes::FOLDER_DIALOG,
        };
        let takes_focus = std::mem::take(&mut self.takes_focus);
        let modal = show_framed(
            ui,
            palette,
            frame,
            |ui| draw_choices(ui, palette, reader, fonts, takes_focus),
            |ui, chosen| {
                let close = ui.button("Close");
                mark_focus(ui, &close, palette);
                if takes_focus && fonts.installed.is_empty() {
                    close.request_focus();
                }
                chosen.closes = close.clicked();
            },
        );
        if modal.inner.closes || modal.should_close() {
            self.is_open = false;
        }
        modal.inner.font
    }
}

/// The choices, each applied at once to `reader`, as a form: the font as a
/// list, the sizes as sliders with their values, then wrapping.
fn draw_choices(
    ui: &mut Ui,
    palette: &Palette,
    reader: &mut ReaderSettings,
    fonts: &LogFonts,
    takes_focus: bool,
) -> Chosen {
    let mut chosen = Chosen::default();
    let labels = [FONT, TEXT_SIZE, LINE_SPACING, LINES, SAMPLE];
    form(ui, "reader settings", &labels, |ui, shape| {
        // One choice, one control: the list opens only when it is wanted.
        row(ui, FONT, |ui| {
            if fonts.installed.is_empty() {
                ui.label(fonts.current);
                return;
            }
            let combo = ComboBox::from_id_salt("log font")
                .selected_text(fonts.current)
                .width(shape.control)
                .show_ui(ui, |ui| {
                    for &font in &fonts.installed {
                        let item = ui.selectable_label(font == fonts.current, font);
                        if item.clicked() && font != fonts.current {
                            chosen.font = Some(font);
                        }
                    }
                });
            name_control(ui, palette, &combo.response, "Log font".to_owned());
            if takes_focus {
                combo.response.request_focus();
            }
        });
        ui.spacing_mut().slider_width = shape.slider(ui, WIDEST_VALUE);
        let size_range = sizes::LOG_TEXT_MIN..=sizes::LOG_TEXT_MAX;
        if let Some(size) = pixels(ui, palette, TEXT_SIZE, reader.font_size(), size_range) {
            reader.set_font_size(size);
        }
        let gap_range = sizes::LINE_GAP_MIN..=sizes::LINE_GAP_MAX;
        if let Some(gap) = pixels(ui, palette, LINE_SPACING, reader.line_gap(), gap_range) {
            reader.set_line_gap(gap);
        }
        row(ui, LINES, |ui| {
            let mut wraps = reader.wraps();
            let wrap = check_box(ui, palette, &mut wraps, "Wrap long lines");
            name_control(ui, palette, &wrap, "Wrap long lines".to_owned());
            if wrap.changed() {
                reader.set_wraps(wraps);
            }
        });
        row(ui, SAMPLE, |ui| {
            draw_sample(ui, palette, reader, shape.control)
        });
    });
    chosen
}

/// Two lines of log text as the log draws them with `reader`, on the log's
/// background (P45): the font, its size, the room between lines, and
/// whether a long line wraps or is cut.
fn draw_sample(ui: &mut Ui, palette: &Palette, reader: &ReaderSettings, width: f32) {
    let font = FontId::monospace(reader.font_size());
    let wraps = reader.wraps();
    Frame::new()
        .fill(palette.background)
        .inner_margin(Margin::same(sizes::SPACE as i8))
        .show(ui, |ui| {
            let inside = width - 2.0 * sizes::SPACE;
            ui.set_width(inside);
            ui.spacing_mut().item_spacing.y = reader.line_gap();
            for line in SAMPLE_LINES {
                let text = RichText::new(line)
                    .font(font.clone())
                    .color(palette.primary_text);
                let label = if wraps {
                    Label::new(text).wrap()
                } else {
                    Label::new(text).truncate()
                };
                ui.add(label);
            }
        });
}

const FONT: &str = "Font";
const TEXT_SIZE: &str = "Text size";
const LINE_SPACING: &str = "Line spacing";
const LINES: &str = "Long lines";
const SAMPLE: &str = "Sample";
/// What the sample shows: a short line and one longer than the dialog.
const SAMPLE_LINES: [&str; 2] = [
    "09:00:01.250 INFO  Request started",
    "09:00:02.875 ERROR Payment gateway timed out after 30000 ms for order 4711",
];
/// The widest value a slider writes after it.
const WIDEST_VALUE: &str = "24 px";

/// One row of sizes: its name, a slider for whole pixels and its value.
/// The arrow keys move it by one. Returns the new value if it moved.
fn pixels(
    ui: &mut Ui,
    palette: &Palette,
    name: &str,
    value: f32,
    range: RangeInclusive<f32>,
) -> Option<f32> {
    let mut value = value;
    let response = row(ui, name, |ui| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = sizes::GAP;
            // Without egui's own field for the value: one stop for Tab.
            let slider = Slider::new(&mut value, range)
                .step_by(1.0)
                .show_value(false);
            let response = ui.add(slider);
            ui.label(format!("{value} px"));
            response
        })
        .inner
    });
    name_control(ui, palette, &response, name.to_owned());
    response.changed().then_some(value)
}

#[derive(Default)]
struct Chosen {
    font: Option<&'static str>,
    closes: bool,
}
