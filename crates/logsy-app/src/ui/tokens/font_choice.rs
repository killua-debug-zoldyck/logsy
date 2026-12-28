//! Which Windows fonts Logsy draws with, and in which order (DESIGN.md
//! "Typography", ADR 0001 "Fonts and text fallback"). `ui::fonts` loads them.

/// A font of the Windows font folder: its name, and its file there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::ui) struct FontFile {
    pub name: &'static str,
    pub file: &'static str,
}

/// A monospaced font for log text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::ui) struct LogFont {
    pub regular: FontFile,
    /// Its bold face, if Windows has one of the same width.
    pub bold: Option<FontFile>,
}

const fn font(name: &'static str, file: &'static str) -> FontFile {
    FontFile { name, file }
}

/// The fonts for log text, best first. Never a proportional one: columns
/// would be wrong.
pub(in crate::ui) const LOG_FONTS: [LogFont; 4] = [
    LogFont {
        regular: font("Consolas", "consola.ttf"),
        bold: Some(font("Consolas Bold", "consolab.ttf")),
    },
    LogFont {
        regular: font("Cascadia Mono", "CascadiaMono.ttf"),
        bold: None,
    },
    LogFont {
        regular: font("Lucida Console", "lucon.ttf"),
        bold: None,
    },
    LogFont {
        regular: font("Courier New", "cour.ttf"),
        bold: Some(font("Courier New Bold", "courbd.ttf")),
    },
];

/// The interface font, chosen over a bundled Inter in ADR 0001.
pub(in crate::ui) const INTERFACE_FONT: FontFile = font("Segoe UI", "segoeui.ttf");
/// The face of panel and dialog headings (DESIGN.md "Typography").
pub(in crate::ui) const HEADING_FONT: FontFile = font("Segoe UI Semibold", "seguisb.ttf");

/// Fonts for Chinese and Japanese characters, in the order they are asked.
pub(in crate::ui) const CHINESE_AND_JAPANESE: [FontFile; 2] = [
    font("Microsoft YaHei", "msyh.ttc"),
    font("Yu Gothic", "YuGothR.ttc"),
];
/// The font for Korean characters.
pub(in crate::ui) const KOREAN: FontFile = font("Malgun Gothic", "malgun.ttf");
/// The font for Indic scripts.
pub(in crate::ui) const INDIC: FontFile = font("Nirmala UI", "Nirmala.ttc");
/// The last font asked, for symbols and any other character.
pub(in crate::ui) const SYMBOLS: FontFile = font("Segoe UI Symbol", "seguisym.ttf");
