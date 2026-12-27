//! Only the UI modules know the UI toolkit (ADR 0001, requirement 3).

use std::fs;
use std::path::Path;

use crate::support::must;

#[test]
fn the_ui_toolkit_is_used_below_src_ui_only() {
    fn visit(folder: &Path, ui: &Path, offenders: &mut Vec<String>) {
        for entry in must(fs::read_dir(folder)) {
            let path = must(entry).path();
            if path == ui {
                continue;
            }
            if path.is_dir() {
                visit(&path, ui, offenders);
                continue;
            }
            let text = must(fs::read_to_string(&path));
            if ["egui::", "eframe::", "winit::", "glow::"]
                .iter()
                .any(|name| text.contains(name))
            {
                offenders.push(path.display().to_string());
            }
        }
    }
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    assert!(source.join("ui").is_dir());
    let mut offenders = Vec::new();
    visit(&source, &source.join("ui"), &mut offenders);
    assert!(offenders.is_empty(), "{offenders:?}");
}

#[test]
fn a_colour_is_made_in_the_palette_only() {
    fn visit(folder: &Path, palette: &Path, offenders: &mut Vec<String>) {
        for entry in must(fs::read_dir(folder)) {
            let path = must(entry).path();
            if path.is_dir() {
                visit(&path, palette, offenders);
            } else if path != palette {
                let text = must(fs::read_to_string(&path));
                if text.contains("Color32::from_") || text.contains("Color32::WHITE") {
                    offenders.push(path.display().to_string());
                }
            }
        }
    }
    let ui = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/ui");
    let palette = ui.join("tokens").join("palette.rs");
    assert!(palette.is_file());
    let mut offenders = Vec::new();
    visit(&ui, &palette, &mut offenders);
    assert!(offenders.is_empty(), "{offenders:?}");
}
