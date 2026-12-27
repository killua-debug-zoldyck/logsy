//! Fonts for other scripts are read only when a character needs them.

use std::fs;

use eframe::egui::{FontFamily, epaint::text::FallbackRequest};
use logsy_app::ui::{LoadedFonts, load_fonts};

use crate::support::{Folder, must};

/// The fonts that egui would ask for `character`, in order.
fn offered(fonts: &LoadedFonts, character: char) -> Vec<String> {
    let cluster = character.to_string();
    let request = FallbackRequest {
        cluster: &cluster,
        family: &FontFamily::Monospace,
    };
    fonts
        .fallback_providers()
        .iter()
        .filter_map(|provider| provider.font_for(&request))
        .map(|font| font.name)
        .collect()
}

fn folder_with_every_font() -> Folder {
    let folder = Folder::new();
    for name in [
        "consola.ttf",
        "segoeui.ttf",
        "msyh.ttc",
        "YuGothR.ttc",
        "malgun.ttf",
        "Nirmala.ttc",
        "seguisym.ttf",
    ] {
        folder.font(name);
    }
    folder
}

#[test]
fn each_script_gets_its_fonts_in_the_order_of_the_adr() {
    let folder = folder_with_every_font();
    let fonts = must(load_fonts(&folder.0, None));
    assert_eq!(
        offered(&fonts, '漢'),
        ["Microsoft YaHei", "Yu Gothic", "Segoe UI Symbol"]
    );
    assert_eq!(
        offered(&fonts, 'か'),
        ["Microsoft YaHei", "Yu Gothic", "Segoe UI Symbol"]
    );
    assert_eq!(offered(&fonts, '한'), ["Malgun Gothic", "Segoe UI Symbol"]);
    assert_eq!(offered(&fonts, 'न'), ["Nirmala UI", "Segoe UI Symbol"]);
    assert_eq!(offered(&fonts, '→'), ["Segoe UI Symbol"]);
}

#[test]
fn nothing_is_read_before_a_character_needs_it() {
    let folder = folder_with_every_font();
    let fonts = must(load_fonts(&folder.0, None));
    // Loading did not read it: it can still disappear, and is then missing.
    must(fs::remove_file(folder.0.join("malgun.ttf")));
    assert_eq!(offered(&fonts, '한'), ["Segoe UI Symbol"]);
}

#[test]
fn a_font_is_read_once() {
    let folder = folder_with_every_font();
    let fonts = must(load_fonts(&folder.0, None));
    assert_eq!(offered(&fonts, 'न').len(), 2);
    must(fs::remove_file(folder.0.join("Nirmala.ttc")));
    must(fs::remove_file(folder.0.join("seguisym.ttf")));
    assert_eq!(offered(&fonts, 'ப'), ["Nirmala UI", "Segoe UI Symbol"]);
}

#[test]
fn a_fallback_file_that_is_no_font_is_not_offered() {
    let folder = folder_with_every_font();
    must(fs::write(folder.0.join("malgun.ttf"), "not a font"));
    let fonts = must(load_fonts(&folder.0, None));
    assert_eq!(offered(&fonts, '한'), ["Segoe UI Symbol"]);
}
