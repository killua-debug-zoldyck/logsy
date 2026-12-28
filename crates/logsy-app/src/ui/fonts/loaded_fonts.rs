use std::path::Path;
use std::sync::Arc;

use eframe::egui::epaint::text::FontProvider;
use eframe::egui::{Context, FontData, FontDefinitions, FontFamily, FontId, TextStyle};

use super::{FontError, fallback_font, font_file};
use crate::ui::sizes;
use crate::ui::tokens::font_choice::{HEADING_FONT, INTERFACE_FONT, LOG_FONTS, LogFont};

/// The family of bold log text. It exists only if the log font has a bold
/// face ([`LoadedFonts::definitions`]).
pub fn bold_log_family() -> FontFamily {
    FontFamily::Name("bold log text".into())
}

/// The family of headings: Segoe UI Semibold where Windows has it, then the
/// interface fonts. It exists once Logsy's fonts are installed; egui's own
/// fonts, as in tests, have only the plain interface font for headings.
pub fn heading_family() -> FontFamily {
    FontFamily::Name("heading".into())
}

/// The fonts that Logsy draws with, ready to be installed.
pub struct LoadedFonts {
    definitions: FontDefinitions,
    fallback: Vec<Arc<dyn FontProvider>>,
    log_font: &'static str,
    interface_font: &'static str,
    /// The log font that was asked for, if it is not the one used.
    missing_choice: Option<String>,
}

/// Loads the log font, its bold face and the interface font from the Windows
/// font folder. Fonts for other scripts are read later, when a character needs one.
///
/// The log font is `chosen` if it is one of the monospaced fonts Logsy
/// knows and is installed. Otherwise it is the first installed one, Consolas
/// first, and [`LoadedFonts::missing_choice`] names the one asked for. A
/// proportional font is never used for log text, whatever is asked.
///
/// Without Segoe UI the interface uses the log font.
///
/// # Errors
///
/// Returns [`FontError::NoLogFont`] if none of the monospaced fonts can be
/// used.
pub fn load_fonts(folder: &Path, chosen: Option<&str>) -> Result<LoadedFonts, FontError> {
    let mut tried = Vec::new();
    let is_chosen = |font: &&LogFont| Some(font.regular.name) == chosen;
    let first = LOG_FONTS.iter().filter(is_chosen);
    let log = first.chain(LOG_FONTS.iter()).find_map(|font| {
        match font_file::read(&folder.join(font.regular.file)) {
            Ok(bytes) => Some((font, bytes)),
            Err(reason) => {
                if !tried.iter().any(|(name, _)| *name == font.regular.name) {
                    tried.push((font.regular.name, reason));
                }
                None
            }
        }
    });
    let Some((log, log_bytes)) = log else {
        return Err(FontError::NoLogFont {
            folder: folder.to_owned(),
            tried,
        });
    };

    let log_font = log.regular.name;
    let mut definitions = FontDefinitions::empty();
    let mut chain = vec![log_font.to_owned()];
    definitions.font_data.insert(
        log_font.to_owned(),
        Arc::new(FontData::from_owned(log_bytes)),
    );
    let mut interface_font = log_font;
    if let Ok(bytes) = font_file::read(&folder.join(INTERFACE_FONT.file)) {
        let name = INTERFACE_FONT.name;
        definitions
            .font_data
            .insert(name.to_owned(), Arc::new(FontData::from_owned(bytes)));
        chain.push(name.to_owned());
        interface_font = name;
    }

    // Without a bold face there is no family for it, and the log view marks
    // warnings in another way.
    if let Some(bold) = log.bold
        && let Ok(bytes) = font_file::read(&folder.join(bold.file))
    {
        let name = bold.name;
        definitions
            .font_data
            .insert(name.to_owned(), Arc::new(FontData::from_owned(bytes)));
        let mut bold_chain = vec![name.to_owned()];
        bold_chain.extend(chain.iter().cloned());
        definitions.families.insert(bold_log_family(), bold_chain);
    }

    // Each font is the first fallback of the other.
    definitions
        .families
        .insert(FontFamily::Monospace, chain.clone());
    chain.reverse();
    let mut heading_chain = chain.clone();
    if let Ok(bytes) = font_file::read(&folder.join(HEADING_FONT.file)) {
        let name = HEADING_FONT.name;
        definitions
            .font_data
            .insert(name.to_owned(), Arc::new(FontData::from_owned(bytes)));
        heading_chain.insert(0, name.to_owned());
    }
    definitions.families.insert(heading_family(), heading_chain);
    definitions.families.insert(FontFamily::Proportional, chain);

    Ok(LoadedFonts {
        definitions,
        fallback: fallback_font::in_order(folder),
        log_font,
        interface_font,
        missing_choice: chosen.filter(|name| *name != log_font).map(str::to_owned),
    })
}

/// The monospaced fonts Logsy knows that are installed in `folder`, in
/// Logsy's order: the log fonts that can be chosen. Only the start of each
/// file is read.
pub fn installed_log_fonts(folder: &Path) -> Vec<&'static str> {
    let installed = LOG_FONTS
        .iter()
        .filter(|font| font_file::is_font(&folder.join(font.regular.file)));
    installed.map(|font| font.regular.name).collect()
}

impl LoadedFonts {
    /// Name of the font for log text.
    pub fn log_font(&self) -> &'static str {
        self.log_font
    }

    /// Name of the font for the interface.
    pub fn interface_font(&self) -> &'static str {
        self.interface_font
    }

    /// The log font that was asked for, if it could not be used: not
    /// installed, not a font, or not a monospaced font Logsy knows.
    pub fn missing_choice(&self) -> Option<&str> {
        self.missing_choice.as_deref()
    }

    /// The fonts and the order in which each family uses them.
    pub fn definitions(&self) -> &FontDefinitions {
        &self.definitions
    }

    /// The fonts for characters that the main fonts lack, in the order they
    /// are asked.
    pub fn fallback_providers(&self) -> &[Arc<dyn FontProvider>] {
        &self.fallback
    }

    /// Makes egui draw with these fonts. Call it before the first frame. A
    /// character that no font has is drawn as a box.
    pub fn install(self, ctx: &Context) {
        ctx.set_fonts(self.definitions);
        ctx.set_font_providers(self.fallback);
        let heading = FontId::new(sizes::HEADING, heading_family());
        ctx.all_styles_mut(|style| {
            style
                .text_styles
                .insert(TextStyle::Heading, heading.clone());
        });
    }
}
