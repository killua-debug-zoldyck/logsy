//! Line numbers pass WCAG AA (4.5:1) where they are drawn: in Neutral
//! violet and in each contrast theme of Windows 11, for the numbers of other
//! lines and for the number of the line with the caret.

use eframe::egui::{Color32, Event, FullOutput, Pos2, Shape, pos2};
use logsy_app::ui::{NEUTRAL_VIOLET, Palette, apply_tokens};
use logsy_platform::{ContrastColours, SystemColour};

use crate::colour_math::contrast;
use crate::log_window::{Window, press};
use crate::support::texts;

/// WCAG 2 AA for normal text; line numbers are 12 px.
const AA: f64 = 4.5;

fn colour([red, green, blue]: [u8; 3]) -> SystemColour {
    SystemColour { red, green, blue }
}

/// A contrast theme from the `[Control Panel\Colors]` of a file in
/// `C:\Windows\Resources\Ease of Access Themes`, as Windows 11 ships it
/// (read from build 26300): Window, WindowText, HotTrackingColor, GrayText,
/// Hilight and HilightText.
fn windows_theme(colours: [[u8; 3]; 6]) -> ContrastColours {
    let [
        background,
        text,
        hyperlink,
        inactive_text,
        selected_background,
        selected_text,
    ] = colours.map(colour);
    ContrastColours {
        background,
        text,
        hyperlink,
        inactive_text,
        selected_background,
        selected_text,
    }
}

/// Every palette the log can be drawn in that Logsy can know of.
fn palettes() -> Vec<(&'static str, Palette)> {
    let themes = [
        (
            "Aquatic (hcblack)",
            [
                [32, 32, 32],
                [255, 255, 255],
                [117, 233, 252],
                [166, 166, 166],
                [142, 227, 240],
                [38, 59, 80],
            ],
        ),
        (
            "Desert (hcwhite)",
            [
                [255, 250, 239],
                [61, 61, 61],
                [28, 94, 117],
                [103, 103, 103],
                [144, 57, 9],
                [255, 245, 227],
            ],
        ),
        (
            "Dusk (hc1)",
            [
                [45, 50, 54],
                [255, 255, 255],
                [112, 235, 222],
                [166, 166, 166],
                [161, 191, 222],
                [33, 45, 59],
            ],
        ),
        (
            "Night sky (hc2)",
            [
                [0, 0, 0],
                [255, 255, 255],
                [128, 128, 255],
                [166, 166, 166],
                [214, 180, 253],
                [43, 43, 43],
            ],
        ),
    ];
    let mut all = vec![("Neutral violet", NEUTRAL_VIOLET)];
    for (name, colours) in themes {
        all.push((name, Palette::for_system(Some(&windows_theme(colours)))));
    }
    all
}

/// The fill that is drawn last below `at`: what a text there is seen on.
fn fill_at(output: &FullOutput, at: Pos2) -> Option<Color32> {
    let mut fill = None;
    for clipped in &output.shapes {
        if let Shape::Rect(rect) = &clipped.shape
            && rect.fill != Color32::TRANSPARENT
            && rect.rect.contains(at)
            && clipped.clip_rect.contains(at)
        {
            fill = Some(rect.fill);
        }
    }
    fill
}

/// The colour and the place of each line number that is drawn.
fn numbers(output: &FullOutput) -> Vec<(Color32, Pos2)> {
    let mut found = Vec::new();
    for clipped in &output.shapes {
        if let Shape::Text(text) = &clipped.shape
            && ["1", "2", "3"].contains(&text.galley.text())
        {
            let sections = text.galley.job.sections.iter();
            let colour = sections.map(|section| section.format.color).next();
            let place = text.pos + text.galley.size() / 2.0;
            found.extend(colour.map(|colour| (colour, place)));
        }
    }
    found
}

fn check(name: &str, output: &FullOutput) -> usize {
    let found = numbers(output);
    for (colour, place) in &found {
        let behind = fill_at(output, *place);
        let behind = behind.unwrap_or_else(|| panic!("{name}: nothing behind {place:?}"));
        let ratio = contrast(*colour, behind);
        assert!(
            ratio >= AA,
            "{name}: {colour:?} on {behind:?} is {ratio:.2}:1"
        );
    }
    found.len()
}

#[test]
fn line_numbers_pass_aa_in_every_palette() {
    for (name, palette) in palettes() {
        let mut window = Window::showing(b"one\ntwo\nthree\n");
        apply_tokens(&window.ctx, &palette);
        window.main.set_palette(palette);
        let output = window.settle();
        assert_eq!(check(name, &output), 3, "{name}: three numbers");

        // The line with the caret has a number of its own colour.
        let (rect, _) = texts(&output)
            .into_iter()
            .find(|(_, text)| text == "two")
            .unwrap_or_else(|| panic!("{name}: the line is not drawn"));
        let at = pos2(rect.min.x + 1.0, rect.center().y);
        window.send(vec![Event::PointerMoved(at), press(at, true)]);
        window.send(vec![press(at, false)]);
        let output = window.settle();
        assert_eq!(check(name, &output), 3, "{name}: with a caret");
    }
}
