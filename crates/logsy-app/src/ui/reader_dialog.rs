use std::ops::RangeInclusive;

use eframe::egui::{Slider, Ui};

use super::dialog::{DialogFrame, show_framed};
use super::focus_mark::{mark_focus, name_control};
use super::{Palette, ReaderSettings, sizes};
use crate::ui::check_marks::{check_box, radio};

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
            width: sizes::DIALOG,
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

/// The choices, each applied at once to `reader`.
fn draw_choices(
    ui: &mut Ui,
    palette: &Palette,
    reader: &mut ReaderSettings,
    fonts: &LogFonts,
    takes_focus: bool,
) -> Chosen {
    let mut chosen = Chosen::default();
    ui.label("Log font");
    if fonts.installed.is_empty() {
        ui.label(fonts.current);
    }
    for (index, &font) in fonts.installed.iter().enumerate() {
        let radio = radio(ui, palette, font == fonts.current, font);
        name_control(ui, palette, &radio, format!("Log font {font}"));
        if takes_focus && index == 0 {
            radio.request_focus();
        }
        if radio.clicked() && font != fonts.current {
            chosen.font = Some(font);
        }
    }
    let size_range = sizes::LOG_TEXT_MIN..=sizes::LOG_TEXT_MAX;
    if let Some(size) = pixels(ui, palette, "Text size", reader.font_size(), size_range) {
        reader.set_font_size(size);
    }
    let gap_range = sizes::LINE_GAP_MIN..=sizes::LINE_GAP_MAX;
    if let Some(gap) = pixels(ui, palette, "Line spacing", reader.line_gap(), gap_range) {
        reader.set_line_gap(gap);
    }
    let mut wraps = reader.wraps();
    let wrap = check_box(ui, palette, &mut wraps, "Wrap long lines");
    name_control(ui, palette, &wrap, "Wrap long lines".to_owned());
    if wrap.changed() {
        reader.set_wraps(wraps);
    }
    chosen
}

/// A slider for whole pixels, named `name`, with its value written beside
/// it. The arrow keys move it by one. Returns the new value if it moved.
fn pixels(
    ui: &mut Ui,
    palette: &Palette,
    name: &str,
    value: f32,
    range: RangeInclusive<f32>,
) -> Option<f32> {
    let mut value = value;
    // Without egui's own field for the value: one stop for Tab, not two.
    let response = ui
        .horizontal(|ui| {
            ui.label(name);
            let slider = Slider::new(&mut value, range)
                .step_by(1.0)
                .show_value(false);
            let response = ui.add(slider);
            ui.label(format!("{value} px"));
            response
        })
        .inner;
    name_control(ui, palette, &response, name.to_owned());
    response.changed().then_some(value)
}

#[derive(Default)]
struct Chosen {
    font: Option<&'static str>,
    closes: bool,
}
