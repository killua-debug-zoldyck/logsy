//! The Reader settings dialog: opened with Ctrl + Comma, every
//! control reached with Tab and named for screen readers, and each change
//! applied to the log at once.

use std::num::NonZeroU64;
use std::sync::Arc;

use eframe::egui::accesskit::Role;
use eframe::egui::{Key, Modifiers};
use logsy_app::ui::sizes;
use logsy_app::{PreferenceStore, UpdateSignal};
use logsy_platform::{Settings, load_settings};

use crate::accessible::{name, spoken, tree};
use crate::log_window::{Window, key, key_with, lines, rows};
use crate::support::{all_text, must};

const CTRL: Modifiers = Modifiers::CTRL;

/// A window with three log fonts installed, and its dialog open.
fn with_dialog() -> Window {
    let mut window = spoken(Window::showing(&lines(200)));
    window
        .main
        .set_log_fonts(vec!["Consolas", "Cascadia Mono", "Courier New"], "Consolas");
    window.act(vec![key_with(Key::Comma, CTRL)]);
    window
}

/// The names of the controls that Tab reaches in turn, from the focus on.
fn tab_order(window: &mut Window, count: usize) -> Vec<(Role, String)> {
    let mut seen = vec![tree(window).focus()];
    for _ in 1..count {
        window.act(vec![key(Key::Tab)]);
        seen.push(tree(window).focus());
    }
    seen
}

/// Presses Tab until the control named `wanted` has the keyboard.
fn tab_to(window: &mut Window, wanted: &str) {
    for _ in 0..60 {
        if tree(window).focus().1 == wanted {
            return;
        }
        window.act(vec![key(Key::Tab)]);
    }
    panic!("Tab never reaches {wanted:?}");
}

#[test]
fn ctrl_comma_opens_a_named_dialog_whose_controls_tab_reaches() {
    let mut window = with_dialog();
    let tree_now = tree(&mut window);
    let dialogs = tree_now.all(Role::Dialog);
    assert!(
        dialogs
            .iter()
            .any(|dialog| name(dialog) == "Reader settings"),
        "no Reader settings dialog"
    );
    let order = tab_order(&mut window, 5);
    let names: Vec<&str> = order.iter().map(|(_, name)| name.as_str()).collect();
    assert_eq!(
        names,
        [
            "Log font",
            "Text size",
            "Line spacing",
            "Wrap long lines",
            "Close"
        ]
    );
    assert_eq!(order[0].0, Role::ComboBox);
    assert_eq!(order[1].0, Role::Slider);
    assert_eq!(order[3].0, Role::CheckBox);
    assert_eq!(order[4].0, Role::Button);
}

#[test]
fn the_keyboard_changes_size_and_spacing_at_once() {
    let mut window = with_dialog();
    let before = rows(&window.settle()).len();
    tab_to(&mut window, "Text size");
    window.act(vec![key(Key::ArrowRight), key(Key::ArrowRight)]);
    assert_eq!(window.main.log().font_size(), sizes::LOG_TEXT + 2.0);
    window.act(vec![key(Key::Tab)]);
    for _ in 0..20 {
        window.act(vec![key(Key::ArrowRight)]);
    }
    assert_eq!(window.main.log().reader().line_gap(), sizes::LINE_GAP_MAX);
    // Larger text and more space between lines: fewer of them fit.
    window.act(vec![key(Key::Escape)]);
    let after = rows(&window.settle()).len();
    assert!(after < before, "{after} rows, {before} before");
    assert!(tree(&mut window).all(Role::Dialog).is_empty(), "closed");
}

#[test]
fn choosing_a_font_asks_for_it_once() {
    let mut window = with_dialog();
    assert_eq!(window.main.take_font_choice(), None);
    // One control for the font: it has the keyboard, and Space opens its
    // list, in which Tab goes from font to font.
    assert_eq!(tree(&mut window).focus().1, "Log font");
    window.act(vec![key(Key::Space)]);
    for _ in 0..4 {
        if tree(&mut window).focus().1 == "Cascadia Mono" {
            break;
        }
        window.act(vec![key(Key::Tab)]);
    }
    assert_eq!(tree(&mut window).focus().1, "Cascadia Mono");
    window.act(vec![key(Key::Space)]);
    assert_eq!(
        window.main.take_font_choice(),
        Some("Cascadia Mono".to_owned())
    );
    assert_eq!(window.main.take_font_choice(), None);
    assert_eq!(window.main.log().reader().log_font(), Some("Cascadia Mono"));
}

#[test]
fn a_font_that_is_not_installed_is_reported() {
    let mut window = Window::showing(&lines(5));
    window.main.log_font_loaded("Consolas", Some("Fira Code"));
    let text = all_text(&window.settle());
    assert!(
        text.contains("The log font Fira Code is not installed or is not monospaced"),
        "{text}"
    );
    assert!(text.contains("log text is in Consolas"), "{text}");
}

#[test]
fn the_bar_of_the_log_opens_the_dialog_too() {
    let mut window = spoken(Window::showing(&lines(5)));
    tab_to(&mut window, "Reader settings");
    window.act(vec![key(Key::Space)]);
    let tree_now = tree(&mut window);
    let dialogs = tree_now.all(Role::Dialog);
    assert!(
        dialogs
            .iter()
            .any(|dialog| name(dialog) == "Reader settings")
    );
}

#[test]
fn changes_are_kept_in_the_settings_file() {
    let mut window = with_dialog();
    let place = window.folder.0.join(r"logsy settings\settings.toml");
    let signal = Arc::new(UpdateSignal::new(|| {}));
    let loaded = Settings {
        result_cap: NonZeroU64::new(9),
        ..Settings::default()
    };
    let store = must(PreferenceStore::start(Some(place.clone()), loaded, signal));
    window.main.keep_preferences(store);
    tab_to(&mut window, "Text size");
    window.act(vec![key(Key::ArrowLeft)]);
    let Window { main, folder, .. } = window;
    must(main.shutdown());
    let saved = load_settings(&place).settings;
    assert_eq!(saved.log_font_size, NonZeroU64::new(13));
    assert_eq!(saved.result_cap, NonZeroU64::new(9), "the rest is kept");
    drop(folder);
}

#[test]
fn kept_preferences_apply_when_the_window_starts() {
    let mut window = Window::showing(&lines(5));
    let signal = Arc::new(UpdateSignal::new(|| {}));
    let loaded = Settings {
        log_font_size: NonZeroU64::new(99),
        line_gap: Some(0),
        ..Settings::default()
    };
    window
        .main
        .keep_preferences(must(PreferenceStore::start(None, loaded, signal)));
    assert_eq!(window.main.log().font_size(), sizes::LOG_TEXT_MAX);
    assert_eq!(window.main.log().reader().line_gap(), 0.0);
}

/// An unchecked box can be seen: its edge is at least 3:1 against the
/// dialog, as WCAG asks of the shape of a control (UI polish P34). egui's
/// own box is the fill of an idle control with no edge.
#[test]
fn an_unchecked_box_has_an_edge_that_can_be_seen() {
    use crate::accessible::luminance;
    use eframe::egui::Shape;
    use logsy_app::ui::NEUTRAL_VIOLET;
    let mut window = with_dialog();
    let output = window.settle();
    let label = crate::support::texts(&output)
        .into_iter()
        .find(|(_, text)| text == "Wrap long lines")
        .expect("the wrap checkbox")
        .0;
    let edge = output
        .shapes
        .iter()
        .find_map(|clipped| match &clipped.shape {
            Shape::Rect(shape)
                if shape.rect.max.x <= label.min.x
                    && shape.rect.center().y.round() == label.center().y.round()
                    && shape.stroke.width > 0.0 =>
            {
                Some(shape.stroke.color)
            }
            _ => None,
        })
        .expect("the box beside the label has an edge");
    let (a, b) = (luminance(edge), luminance(NEUTRAL_VIOLET.surface));
    let ratio = (a.max(b) + 0.05) / (a.min(b) + 0.05);
    assert!(ratio >= 3.0, "edge {edge:?} is {ratio}:1");
}

#[test]
fn the_sample_shows_the_text_as_the_log_draws_it() {
    let mut window = with_dialog();
    let long = |window: &mut Window| {
        let drawn = crate::support::texts(&window.settle());
        let found = drawn
            .iter()
            .find(|(_, text)| text.starts_with("09:00:02.875 ERROR"))
            .map(|(rect, _)| *rect);
        found.unwrap_or_else(|| panic!("no sample: {drawn:?}"))
    };
    let cut = long(&mut window);
    tab_to(&mut window, "Wrap long lines");
    window.act(vec![key(Key::Space)]);
    let wrapped = long(&mut window);
    assert!(
        wrapped.height() > 1.5 * cut.height(),
        "the long line does not wrap: {cut:?} {wrapped:?}"
    );
}
