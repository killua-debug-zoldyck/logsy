//! Text in the fonts that Windows itself installs: every script of
//! ADR 0001 is drawn, a character that no font has is a box, and what egui
//! does with right-to-left text. Unlike the other tests, these read the
//! fonts of this machine's Windows folder; CI runs them on Windows.

use std::sync::Arc;

use eframe::egui::epaint::text::MissingGlyphPolicy;
use eframe::egui::{Color32, Context, FontFamily, FontId, Galley, RawInput};
use logsy_app::ui::{load_fonts, windows_font_folder};

/// A context with Logsy's fonts, after one frame so that egui uses them.
fn context(missing: MissingGlyphPolicy) -> Context {
    let folder = match windows_font_folder(|name| std::env::var_os(name)) {
        Ok(folder) => folder,
        Err(error) => panic!("{error}"),
    };
    let fonts = match load_fonts(&folder, None) {
        Ok(fonts) => fonts,
        Err(error) => panic!("{error}"),
    };
    let ctx = Context::default();
    fonts.install(&ctx);
    ctx.set_missing_glyph_policy(missing);
    // No renderer takes the font atlas here.
    ctx.run_ui(RawInput::default(), |_| {})
        .textures_delta
        .clear();
    ctx
}

fn lay_out(ctx: &Context, text: &str, family: FontFamily) -> Arc<Galley> {
    ctx.fonts_mut(|fonts| {
        fonts.layout_no_wrap(text.to_owned(), FontId::new(13.0, family), Color32::WHITE)
    })
}

/// One line of each script that ADR 0001 names, as it can stand in a log.
const SCRIPTS: [(&str, &str); 8] = [
    ("Latin", "Zürich: naïve façade, 42 € — ok"),
    ("Cyrillic", "Ошибка: файл не найден"),
    ("Chinese", "错误：找不到文件"),
    ("Japanese", "エラー：ファイルが見つかりません"),
    ("Korean", "오류: 파일을 찾을 수 없습니다"),
    ("Devanagari", "त्रुटि: फ़ाइल नहीं मिली"),
    ("symbols", "✓ ✗ → ⚠ ★"),
    ("emoji", "😀 🔥 ✅ 🚀"),
];

#[test]
fn every_script_of_the_adr_is_drawn_without_a_box() {
    // With this policy egui panics at the first character it cannot draw.
    let ctx = context(MissingGlyphPolicy::Panic);
    for family in [FontFamily::Monospace, FontFamily::Proportional] {
        for (script, text) in SCRIPTS {
            let galley = lay_out(&ctx, text, family.clone());
            assert!(galley.size().x > 0.0, "{script} in {family:?}");
        }
    }
}

#[test]
fn a_character_that_no_font_has_is_a_visible_box() {
    let ctx = context(MissingGlyphPolicy::Tofu);
    let galley = lay_out(&ctx, "\u{10FFFD}", FontFamily::Monospace);
    let glyphs = &galley.rows[0].glyphs;
    assert_eq!(glyphs.len(), 1);
    assert!(glyphs[0].advance_width > 0.0);
    assert!(
        !galley.rows[0].visuals.mesh.is_empty(),
        "nothing is painted"
    );
}

/// Where egui draws the first glyph of `character`.
fn x_of(galley: &Galley, character: char) -> f32 {
    let glyphs = &galley.rows[0].glyphs;
    match glyphs.iter().find(|glyph| glyph.chr == character) {
        Some(glyph) => glyph.pos.x,
        None => panic!("{character:?} is not drawn"),
    }
}

/// egui 0.38 has no bidirectional algorithm: Hebrew in a Latin line keeps the
/// order in which it is stored when Segoe UI draws it, but is turned around
/// when a fallback font does. ADR 0001 records this as a limitation; this
/// test fails when an egui upgrade changes it, so that the ADR is updated.
#[test]
fn right_to_left_text_has_no_reliable_order_in_egui() {
    let ctx = context(MissingGlyphPolicy::Panic);
    let line = "ab \u{5D0}\u{5D1}\u{5D2} cd"; // Alef, bet, gimel
    let interface = lay_out(&ctx, line, FontFamily::Proportional);
    assert!(x_of(&interface, '\u{5D0}') < x_of(&interface, '\u{5D2}'));
    let log = lay_out(&ctx, line, FontFamily::Monospace);
    assert!(x_of(&log, '\u{5D0}') > x_of(&log, '\u{5D2}'));
    // Both keep the Latin text around it in place.
    assert!(x_of(&log, 'b') < x_of(&log, '\u{5D2}'));
    assert!(x_of(&log, '\u{5D0}') < x_of(&log, 'c'));
}

/// Headings are Segoe UI Semibold (DESIGN.md "Typography"), and stay so when
/// the tokens are applied again, as a contrast theme does.
#[test]
fn headings_are_semibold_and_keep_it_when_the_tokens_change() {
    use eframe::egui::TextStyle;
    use logsy_app::ui::{NEUTRAL_VIOLET, apply_tokens, heading_family};
    let ctx = context(MissingGlyphPolicy::default());
    apply_tokens(&ctx, &NEUTRAL_VIOLET);
    let heading = ctx.style_of(eframe::egui::Theme::Dark).text_styles[&TextStyle::Heading].clone();
    assert_eq!(heading.family, heading_family());
    let words = "How app-server.log is read";
    let semibold = lay_out(&ctx, words, heading_family()).size().x;
    let regular = lay_out(&ctx, words, FontFamily::Proportional).size().x;
    assert!(semibold > regular, "Semibold {semibold}, regular {regular}");
}
