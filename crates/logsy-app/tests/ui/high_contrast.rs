//! Windows High Contrast: with a contrast theme on, every
//! colour drawn, egui's own widgets included, is one of the theme's, and each
//! text is drawn on the background that the theme pairs it with.

use std::collections::BTreeSet;
use std::time::{Duration, Instant};

use eframe::egui::text::LayoutJob;
use eframe::egui::{Color32, Context, Key, Modifiers, Theme};
use logsy_app::ui::{NEUTRAL_VIOLET, Palette, apply_tokens};
use logsy_platform::{ContrastColours, SystemColour};

use crate::levels::{LOG, jobs};
use crate::log_window::{Window, key_with};
use crate::search::search;
use crate::style::colours_of;

fn colour(red: u8, green: u8, blue: u8) -> SystemColour {
    SystemColour { red, green, blue }
}

/// A made-up theme whose six colours are all different, and none of Neutral
/// violet.
pub fn theme() -> ContrastColours {
    ContrastColours {
        background: colour(0, 0, 1),
        text: colour(255, 255, 254),
        hyperlink: colour(255, 255, 2),
        inactive_text: colour(3, 255, 3),
        selected_background: colour(4, 4, 255),
        selected_text: colour(255, 5, 255),
    }
}

fn rgb(colour: SystemColour) -> Color32 {
    Color32::from_rgb(colour.red, colour.green, colour.blue)
}

fn theme_colours() -> [Color32; 6] {
    let theme = theme();
    [
        theme.background,
        theme.text,
        theme.hyperlink,
        theme.inactive_text,
        theme.selected_background,
        theme.selected_text,
    ]
    .map(rgb)
}

fn high_contrast() -> Palette {
    Palette::for_system(Some(&theme()))
}

/// Every colour of `palette`.
fn tokens(palette: &Palette) -> Vec<Color32> {
    let mut all = vec![
        palette.background,
        palette.sidebar,
        palette.surface,
        palette.hover,
        palette.border,
        palette.accent,
        palette.selection,
        palette.primary_text,
        palette.secondary_text,
        palette.muted_text,
        palette.information,
        palette.warning,
        palette.error,
        palette.search_match,
        palette.highlight.critical,
        palette.highlight.important,
        palette.highlight.notice,
        palette.highlight.positive,
    ];
    all.extend(palette.series);
    all.extend(palette.text_on_selection);
    all.extend(palette.control_edge);
    all
}

/// A log window drawn with the theme.
fn window_in_high_contrast() -> Window {
    let mut window = Window::showing(LOG);
    let palette = high_contrast();
    apply_tokens(&window.ctx, &palette);
    window.main.set_palette(palette);
    window
}

#[test]
fn without_high_contrast_the_palette_is_neutral_violet() {
    assert_eq!(Palette::for_system(None), NEUTRAL_VIOLET);
    assert_eq!(NEUTRAL_VIOLET.text_on_selection, None);
    assert_eq!(NEUTRAL_VIOLET.control_edge, None);
}

#[test]
fn every_token_is_a_colour_of_the_theme() {
    let allowed = theme_colours();
    for token in tokens(&high_contrast()) {
        assert!(allowed.contains(&token), "{token:?}");
    }
}

#[test]
fn each_text_is_on_the_background_that_the_theme_pairs_it_with() {
    let theme = theme();
    let palette = high_contrast();
    // Highlights keep only their underline or italic: a tint of the window
    // colour leaves the text on the background the theme pairs it with.
    let on_window = [
        palette.background,
        palette.sidebar,
        palette.surface,
        palette.hover,
        palette.highlight.critical,
        palette.highlight.important,
        palette.highlight.notice,
        palette.highlight.positive,
    ];
    assert!(on_window.iter().all(|&one| one == rgb(theme.background)));
    for text in [
        palette.primary_text,
        palette.secondary_text,
        palette.information,
        palette.warning,
        palette.error,
        palette.border,
    ] {
        assert_eq!(text, rgb(theme.text));
    }
    assert!(palette.series.iter().all(|&one| one == rgb(theme.text)));
    assert_eq!(palette.muted_text, rgb(theme.inactive_text));
    assert_eq!(palette.accent, rgb(theme.hyperlink));
    assert_eq!(palette.selection, rgb(theme.selected_background));
    assert_eq!(palette.search_match, rgb(theme.selected_background));
    assert_eq!(palette.text_on_selection, Some(rgb(theme.selected_text)));
    assert_eq!(palette.control_edge, Some(rgb(theme.text)));
}

#[test]
fn egui_widgets_use_only_the_theme() {
    let ctx = Context::default();
    apply_tokens(&ctx, &NEUTRAL_VIOLET);
    apply_tokens(&ctx, &high_contrast());
    let allowed: BTreeSet<String> = theme_colours()
        .iter()
        .chain([&Color32::TRANSPARENT])
        .map(|colour| format!("{colour:?}"))
        .collect();
    for theme in [Theme::Dark, Theme::Light] {
        let foreign: Vec<_> = colours_of(&ctx, theme)
            .difference(&allowed)
            .cloned()
            .collect();
        assert!(foreign.is_empty(), "{theme:?}: {foreign:?}");
    }
}

#[test]
fn idle_controls_have_an_edge_and_selected_ones_the_highlight_text() {
    let ctx = Context::default();
    apply_tokens(&ctx, &high_contrast());
    let visuals = ctx.style_of(Theme::Dark).visuals.clone();
    let edge = visuals.widgets.inactive.bg_stroke;
    assert!(edge.width > 0.0);
    assert_eq!(edge.color, rgb(theme().text));
    // egui draws the text of a control that is switched on in this colour.
    assert_eq!(visuals.selection.stroke.color, rgb(theme().selected_text));
    // The focus line stays wider than any edge.
    assert!(visuals.widgets.active.bg_stroke.width > edge.width);
}

#[test]
fn level_words_are_the_text_colour_and_muted_ones_the_inactive_text() {
    let mut window = window_in_high_contrast();
    let theme = theme();
    for (word, colour) in [
        ("INFO", theme.text),
        ("WARN", theme.text),
        ("ERROR", theme.text),
        ("DEBUG", theme.inactive_text),
    ] {
        let drawn = jobs(&window.settle(), word);
        assert_eq!(colour_at(&drawn[0], word), rgb(colour), "{word}");
    }
}

/// The colour of `word` in `job`. egui joins pieces of the same look, so
/// a word in the text colour is not a piece of its own.
fn colour_at(job: &LayoutJob, word: &str) -> Color32 {
    let Some(at) = job.text.find(word) else {
        panic!("{word} is not in {:?}", job.text);
    };
    let mut sections = job.sections.iter();
    let section =
        sections.find(|section| section.byte_range.start.0 <= at && at < section.byte_range.end.0);
    match section {
        Some(section) => {
            assert!(
                section.byte_range.end.0 >= at + word.len(),
                "{word} has two looks"
            );
            section.format.color
        }
        None => panic!("{word} is in no piece"),
    }
}

#[test]
fn on_a_selection_all_text_is_the_highlight_text() {
    let mut window = window_in_high_contrast();
    window.act(vec![key_with(Key::A, Modifiers::CTRL)]);
    let selected = rgb(theme().selected_text);
    for word in ["INFO", "ERROR", "DEBUG", "no error found"] {
        let drawn = jobs(&window.settle(), word);
        assert_eq!(drawn.len(), 2, "{word} is drawn once more when selected");
        for section in &drawn[1].sections {
            assert_eq!(section.format.color, selected, "{word}");
        }
    }
}

#[test]
fn a_match_is_highlighted_with_the_highlight_text_on_it() {
    let mut window = window_in_high_contrast();
    search(&mut window, "found");
    let theme = theme();
    let started = Instant::now();
    loop {
        let drawn = jobs(&window.send(Vec::new()), "no error found");
        let marked = drawn
            .iter()
            .flat_map(|job| &job.sections)
            .find(|section| section.format.background == rgb(theme.selected_background));
        if let Some(section) = marked {
            assert_eq!(section.format.color, rgb(theme.selected_text));
            return;
        }
        assert!(
            started.elapsed() < Duration::from_secs(10),
            "no match is marked"
        );
        std::thread::sleep(Duration::from_millis(2));
    }
}

#[test]
fn the_name_of_a_character_that_cannot_be_seen_is_underlined() {
    let mut window = window_in_high_contrast();
    window.main.open(&[window.log("signs.log", b"a\0b NUL\n")]);
    window.settle();
    let drawn = jobs(&window.settle(), "aNULb");
    let job = &drawn[0];
    let underline_at = |at: usize| {
        let mut sections = job.sections.iter();
        let section = sections
            .find(|section| section.byte_range.start.0 <= at && at < section.byte_range.end.0);
        section.map_or(0.0, |section| section.format.underline.width)
    };
    // Its box has the window colour too, so a line sets the name apart.
    assert!(underline_at(job.text.find("aNULb").unwrap_or_default() + 1) > 0.0);
    // The same letters in the log are not underlined.
    assert_eq!(underline_at(job.text.rfind("NUL").unwrap_or_default()), 0.0);
}

/// Every colour that `output` draws.
fn drawn_colours(output: &eframe::egui::FullOutput) -> BTreeSet<String> {
    use eframe::egui::Shape;
    fn collect(shape: &Shape, into: &mut Vec<Color32>) {
        match shape {
            Shape::Vec(shapes) => shapes.iter().for_each(|one| collect(one, into)),
            Shape::Rect(rect) => into.extend([rect.fill, rect.stroke.color]),
            Shape::LineSegment { stroke, .. } => into.push(stroke.color),
            Shape::Circle(circle) => into.extend([circle.fill, circle.stroke.color]),
            Shape::Path(path) => {
                into.push(path.fill);
                if let eframe::egui::epaint::ColorMode::Solid(colour) = path.stroke.color {
                    into.push(colour);
                }
            }
            Shape::Text(text) => {
                into.extend([text.fallback_color, text.underline.color]);
                into.extend(text.override_text_color);
                for section in &text.galley.job.sections {
                    let format = &section.format;
                    into.extend([format.color, format.background, format.underline.color]);
                }
            }
            _ => {}
        }
    }
    let mut colours = Vec::new();
    for clipped in &output.shapes {
        collect(&clipped.shape, &mut colours);
    }
    colours.iter().map(|colour| format!("{colour:?}")).collect()
}

/// The theme's colours, and what a dialog lays over what is behind it.
fn allowed_colours() -> BTreeSet<String> {
    let backdrop = rgb(theme().background).gamma_multiply(0.6);
    theme_colours()
        .iter()
        .chain([&Color32::TRANSPARENT, &backdrop])
        .map(|colour| format!("{colour:?}"))
        .collect()
}

fn assert_only_theme_colours(window: &mut Window, surface: &str) {
    // egui fades a control that cannot be used to half its opacity
    // (`Visuals::disabled_alpha`), as in the log window before the
    // redesign; that fade is left to it.
    let faded = |colour: &String| colour.ends_with("_80");
    let foreign: Vec<_> = drawn_colours(&window.settle())
        .difference(&allowed_colours())
        .filter(|colour| !faded(colour))
        .cloned()
        .collect();
    assert!(foreign.is_empty(), "{surface}: {foreign:?}");
}

fn in_high_contrast(mut window: Window) -> Window {
    let palette = high_contrast();
    apply_tokens(&window.ctx, &palette);
    window.main.set_palette(palette);
    window
}

#[test]
fn the_welcome_screen_and_every_dialog_draw_only_the_themes_colours() {
    let mut log = window_in_high_contrast();
    assert_only_theme_colours(&mut log, "log");
    let mut welcome = in_high_contrast(Window::showing(b"one\n"));
    welcome.act(vec![key_with(Key::W, Modifiers::CTRL)]);
    assert_only_theme_colours(&mut welcome, "welcome");
    for (surface, open) in [
        (
            "Open folder",
            vec![key_with(Key::O, Modifiers::CTRL | Modifiers::SHIFT)],
        ),
        ("Go to", vec![key_with(Key::G, Modifiers::CTRL)]),
        (
            "Reader settings",
            vec![key_with(Key::Comma, Modifiers::CTRL)],
        ),
    ] {
        let mut window = window_in_high_contrast();
        window.act(open);
        assert!(window.text().contains(surface), "{surface} is not open");
        assert_only_theme_colours(&mut window, surface);
    }
    let mut rules = window_in_high_contrast();
    crate::tabs::use_menu(&mut rules, "View", "Highlights…");
    for _ in 0..4 {
        crate::tabs::click_on(&mut rules, "Add rule", 0);
    }
    assert_only_theme_colours(&mut rules, "Highlight rules");
    let mut review = in_high_contrast(crate::dialogs::workspace_review());
    assert!(review.text().contains("Open sources"));
    assert_only_theme_colours(&mut review, "Open workspace");
}
