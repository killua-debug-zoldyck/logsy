//! Measures the memory that each lazily loaded fallback font costs (ADR 0001
//! "Fonts and text fallback"), with the fonts of this machine's
//! Windows. A manual tool: neither `cargo test` nor CI runs it.
//!
//! ```text
//! cargo run --release -p logsy-app --example measure_fallback_fonts -- <seconds>
//! ```
//!
//! It draws one line of each script in turn, in a context without a window,
//! and waits so many seconds after each, so that the private memory of the
//! process can be read from outside before the next one.

use std::error::Error;
use std::io::Write;
use std::time::Duration;

use eframe::egui::{Context, FontFamily, FontId, RawInput, RichText};
use logsy_app::ui::{load_fonts, windows_font_folder};

/// Draws `text` in log text in one frame, as the window would.
fn draw(ctx: &Context, text: &str) {
    let mut output = ctx.run_ui(RawInput::default(), |ui| {
        ui.label(RichText::new(text).font(FontId::new(13.0, FontFamily::Monospace)));
    });
    // No renderer takes the atlas; egui keeps its own copy.
    output.textures_delta.clear();
}

fn main() -> Result<(), Box<dyn Error>> {
    let seconds = std::env::args()
        .nth(1)
        .ok_or("usage: measure_fallback_fonts <seconds>")?;
    let wait = Duration::from_secs(seconds.parse()?);
    let step = |name: &str| -> std::io::Result<()> {
        println!("{name}");
        std::io::stdout().flush()?;
        std::thread::sleep(wait);
        Ok(())
    };
    step("nothing loaded")?;
    let folder = windows_font_folder(|name| std::env::var_os(name))?;
    let ctx = Context::default();
    load_fonts(&folder, None)?.install(&ctx);
    draw(&ctx, "Latin and Cyrillic: Ошибка");
    step("main fonts")?;
    for (script, text) in [
        ("Chinese and Japanese (Microsoft YaHei)", "错误：エラー"),
        ("Korean (Malgun Gothic)", "오류: 파일"),
        ("Devanagari (Nirmala UI)", "त्रुटि: फ़ाइल"),
        ("symbols and emoji (Segoe UI Symbol)", "✓ ✗ ⚠ 😀"),
    ] {
        draw(&ctx, text);
        step(script)?;
    }
    Ok(())
}
