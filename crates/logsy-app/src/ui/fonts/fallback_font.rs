use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

use eframe::egui::FontData;
use eframe::egui::epaint::text::{Blob, FallbackRequest, FontInsert, FontProvider};

use super::font_file;
use crate::ui::tokens::font_choice::{CHINESE_AND_JAPANESE, FontFile, INDIC, KOREAN, SYMBOLS};

/// A font of Windows for characters that the main fonts lack. Its file is
/// read when the first such character is drawn, because the fonts for Chinese,
/// Japanese and Korean take more than 10 MB each.
///
/// egui asks on the UI thread, once for each character, so the first
/// character of a script costs one read of a local file.
struct FallbackFont {
    name: &'static str,
    path: PathBuf,
    is_for: fn(char) -> bool,
    /// The file, or `None` if it cannot be used.
    file: OnceLock<Option<Blob>>,
}

/// The fallback fonts in the order of ADR 0001. Segoe UI, which comes first,
/// is loaded at the start already. egui itself checks whether a font has the
/// character, and asks the next one if not.
pub(super) fn in_order(folder: &Path) -> Vec<Arc<dyn FontProvider>> {
    let font = |font: FontFile, is_for| -> Arc<dyn FontProvider> {
        Arc::new(FallbackFont {
            name: font.name,
            path: folder.join(font.file),
            is_for,
            file: OnceLock::new(),
        })
    };
    let [chinese, japanese] = CHINESE_AND_JAPANESE;
    vec![
        font(chinese, is_chinese_or_japanese),
        font(japanese, is_chinese_or_japanese),
        font(KOREAN, is_korean),
        font(INDIC, is_indic),
        font(SYMBOLS, |_| true),
    ]
}

impl FontProvider for FallbackFont {
    fn font_for(&self, request: &FallbackRequest<'_>) -> Option<FontInsert> {
        let character = request.cluster.chars().next()?;
        if !(self.is_for)(character) {
            return None;
        }
        // A missing file is normal: Windows installs some fonts with their
        // language only. egui then draws a box, so the character stays
        // visible.
        let file = self.file.get_or_init(|| {
            let bytes = font_file::read(&self.path).ok()?;
            Some(Arc::new(bytes))
        });
        let data = FontData::from_blob(Arc::clone(file.as_ref()?), 0);
        Some(FontInsert::new(self.name, data, Vec::new()))
    }
}

fn is_chinese_or_japanese(character: char) -> bool {
    matches!(character,
        '\u{2E80}'..='\u{31FF}' // radicals, punctuation, kana, bopomofo
        | '\u{3400}'..='\u{9FFF}' // ideographs
        | '\u{F900}'..='\u{FAFF}'
        | '\u{FE30}'..='\u{FE4F}'
        | '\u{FF00}'..='\u{FFEF}' // full-width forms
        | '\u{20000}'..='\u{3FFFF}')
        && !is_korean(character)
}

fn is_korean(character: char) -> bool {
    matches!(character,
        '\u{1100}'..='\u{11FF}'
        | '\u{3130}'..='\u{318F}'
        | '\u{A960}'..='\u{A97F}'
        | '\u{AC00}'..='\u{D7FF}')
}

fn is_indic(character: char) -> bool {
    matches!(character,
        '\u{0900}'..='\u{0DFF}' // Devanagari to Sinhala
        | '\u{1CD0}'..='\u{1CFF}'
        | '\u{A8E0}'..='\u{A8FF}')
}
