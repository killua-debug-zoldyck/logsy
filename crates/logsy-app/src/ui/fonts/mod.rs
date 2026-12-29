//! Loads the fonts that `ui::tokens` names from the Windows font folder.
//! Logsy ships none (ADR 0001, "Fonts and text fallback").

mod fallback_font;
mod font_error;
mod font_file;
mod font_folder;
mod loaded_fonts;

pub use font_error::FontError;
pub use font_folder::windows_font_folder;
pub use loaded_fonts::{
    LoadedFonts, bold_log_family, heading_family, installed_log_fonts, load_fonts,
};
