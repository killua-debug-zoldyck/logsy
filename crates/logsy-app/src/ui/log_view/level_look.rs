use eframe::egui::{Color32, FontId, Stroke, TextFormat, Ui};
use logsy_parser::Severity;

use crate::ui::{Palette, bold_log_family, sizes};

/// The widest level word, to compare the widths of two faces.
const SAMPLE: &str = "INFORMATION";
/// How much wider or narrower bold text may be over the whole sample, in
/// pixels. More would move the columns behind a level.
const LARGEST_DIFFERENCE: f32 = 0.5;

/// What sets warnings and errors apart besides their colour.
#[derive(Clone, Debug, PartialEq)]
pub(in crate::ui) enum Emphasis {
    /// The bold face of the log font.
    Bold(FontId),
    /// A line below the word, where there is no bold face of the same width.
    Underline,
}

impl Emphasis {
    /// What can be used with the log font `font`.
    pub(in crate::ui) fn for_font(ui: &Ui, font: &FontId) -> Self {
        let bold = FontId::new(font.size, bold_log_family());
        let has_bold = ui.fonts(|fonts| {
            let families = &fonts.definitions().families;
            families.contains_key(&bold.family)
        });
        let width = |font| super::log_area::width_of(ui, font, SAMPLE);
        if has_bold && (width(&bold) - width(font)).abs() <= LARGEST_DIFFERENCE {
            Self::Bold(bold)
        } else {
            Self::Underline
        }
    }

    /// Makes `format` that of a level word. The word itself stays, so its
    /// meaning does not depend on this.
    pub(in crate::ui) fn apply(&self, format: &mut TextFormat, color: Color32, severity: Severity) {
        format.color = color;
        if severity < Severity::Warning {
            return;
        }
        match self {
            Self::Bold(bold) => format.font_id = bold.clone(),
            Self::Underline => format.underline = Stroke::new(sizes::THIN_LINE, color),
        }
    }
}

/// The colour of a level word (DESIGN.md).
pub(in crate::ui) fn level_color(palette: &Palette, severity: Severity) -> Color32 {
    match severity {
        Severity::Trace | Severity::Debug => palette.muted_text,
        Severity::Info => palette.information,
        Severity::Warning => palette.warning,
        Severity::Error | Severity::Critical => palette.error,
    }
}

/// The same on a selection. Muted text has too little contrast there, and a
/// palette with its own text colour on a selection uses that for every word.
pub(in crate::ui) fn selected_level_color(palette: &Palette, severity: Severity) -> Color32 {
    if let Some(color) = palette.text_on_selection {
        return color;
    }
    match severity {
        Severity::Trace | Severity::Debug => palette.secondary_text,
        Severity::Info | Severity::Warning | Severity::Error | Severity::Critical => {
            level_color(palette, severity)
        }
    }
}
