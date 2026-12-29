//! The frame that every dialog shares (UI redesign phase 8): its title, what
//! it does in one line, its fields with their checks under them, and its
//! buttons at the bottom right.

use eframe::egui::accesskit::{Rect as Bounds, Role};
use eframe::egui::{Event, Id, Key, Modifiers};

use crate::accessible::{Tree, name};
use crate::log_window::{Window, key, key_with, lines};
use crate::support::texts;
use crate::tabs::{click_on, use_menu};

const CTRL: Modifiers = Modifiers::CTRL;

/// A dialog, how it is opened, what it says it does, and its main button.
struct Case {
    title: &'static str,
    purpose: &'static str,
    main: &'static str,
    open: fn() -> Window,
}

fn with_log() -> Window {
    let window = Window::showing(&lines(100));
    window.ctx.enable_accesskit();
    window
}

fn open_folder() -> Window {
    let mut window = Window::new();
    window.ctx.enable_accesskit();
    window.act(vec![key_with(Key::O, CTRL | Modifiers::SHIFT)]);
    window
}

fn go_to() -> Window {
    let mut window = with_log();
    window.act(vec![key_with(Key::G, CTRL)]);
    window
}

fn reader_settings() -> Window {
    let mut window = with_log();
    window.act(vec![key_with(Key::Comma, CTRL)]);
    window
}

fn highlight_rules() -> Window {
    let mut window = with_log();
    use_menu(&mut window, "View", "Highlights…");
    window
}

/// The review of a saved workspace's paths, before any is opened.
pub fn workspace_review() -> Window {
    let mut window = with_log();
    let path = window.folder.0.join("review.logsy");
    window.main.workbench_mut().save_workspace_as(path.clone());
    wait(&mut window);
    window.main.workbench_mut().open_workspace(path);
    wait(&mut window);
    window.settle();
    window
}

fn wait(window: &mut Window) {
    let started = std::time::Instant::now();
    while window.main.workbench().workspace_busy() {
        window.send(Vec::new());
        assert!(
            started.elapsed().as_secs() < 10,
            "the workspace never answers"
        );
    }
}

const CASES: [Case; 5] = [
    Case {
        title: "Open folder",
        purpose: "Opens the files of a folder, each in its own tab. Nothing is changed.",
        main: "Open files",
        open: open_folder,
    },
    Case {
        title: "Go to",
        purpose: "Shows a line or a byte offset of the log.",
        main: "Go",
        open: go_to,
    },
    Case {
        title: "Reader settings",
        purpose: "How log text looks, in every log. Kept for next time.",
        main: "Close",
        open: reader_settings,
    },
    Case {
        title: "Highlight rules",
        purpose: "Applied to every open file. Where rules overlap, the higher one wins.",
        main: "Apply",
        open: highlight_rules,
    },
    Case {
        title: "Open workspace",
        purpose: "Check these paths before Logsy opens them.",
        main: "Open sources",
        open: workspace_review,
    },
];

const CONTROLS: [Role; 7] = [
    Role::Button,
    Role::TextInput,
    Role::CheckBox,
    Role::RadioButton,
    Role::Slider,
    Role::ComboBox,
    Role::ListBox,
];

fn inside(outer: &Bounds, inner: &Bounds) -> bool {
    inner.x0 >= outer.x0 - 0.5
        && inner.x1 <= outer.x1 + 0.5
        && inner.y0 >= outer.y0 - 0.5
        && inner.y1 <= outer.y1 + 0.5
}

#[test]
fn every_dialog_has_its_title_its_purpose_and_its_buttons_at_the_bottom_right() {
    for case in CASES {
        let mut window = (case.open)();
        let output = window.settle();
        let drawn = texts(&output);
        for text in [case.title, case.purpose] {
            assert!(
                drawn.iter().any(|(_, shown)| shown == text),
                "{}: {text:?} is not drawn in {drawn:?}",
                case.title
            );
        }
        let tree = Tree::of(&output);
        let dialogs = tree.all(Role::Dialog);
        assert!(
            dialogs.iter().any(|node| name(node) == case.title),
            "no dialog is named {}",
            case.title
        );
        let area = Id::unique(("dialog", case.title));
        let area = window.ctx.memory(|memory| memory.area_rect(area));
        let Some(area) = area else {
            panic!("{} is not drawn", case.title);
        };
        let dialog = Bounds {
            x0: f64::from(area.min.x),
            y0: f64::from(area.min.y),
            x1: f64::from(area.max.x),
            y1: f64::from(area.max.y),
        };
        let controls: Vec<(String, Bounds)> = CONTROLS
            .iter()
            .flat_map(|role| tree.all(*role))
            .filter_map(|node| Some((name(node), node.bounds()?)))
            .filter(|(_, place)| inside(&dialog, place))
            .collect();
        let main = controls.iter().find(|(name, _)| name == case.main);
        let Some((_, main)) = main else {
            panic!("{}: no {} in {controls:?}", case.title, case.main);
        };
        // The main button is in the lowest row, which ends at the right of
        // the dialog.
        for (other, place) in &controls {
            assert!(
                place.y0 <= main.y0 + 0.5,
                "{}: {other} at {place:?} is below {} at {main:?}",
                case.title,
                case.main
            );
        }
        let right = controls
            .iter()
            .filter(|(_, place)| (place.y0 - main.y0).abs() < 0.5)
            .map(|(_, place)| place.x1)
            .fold(main.x1, f64::max);
        assert!(
            dialog.x1 - right < 20.0,
            "{}: its buttons end at {right} in {dialog:?}",
            case.title
        );
    }
}

/// The text drawn first below the field that `label` names: the field is
/// beside its label, and what is said about it is under it, in the column
/// of the fields.
fn under(window: &mut Window, label: &str) -> Option<String> {
    let drawn = texts(&window.settle());
    let label = drawn
        .iter()
        .find(|(_, text)| text == label)
        .map(|(rect, _)| *rect)?;
    // Its hint or what was typed, on the label's row; egui draws an empty
    // text in a field too.
    let field = drawn
        .iter()
        .filter(|(rect, _)| {
            rect.min.x > label.max.x && (rect.center().y - label.center().y).abs() < 12.0
        })
        .filter(|(_, text)| !text.is_empty())
        .map(|(rect, _)| *rect)
        .min_by(|a, b| a.min.x.total_cmp(&b.min.x))?;
    // The hint is inside the field's margin; what is said starts at its edge.
    let column = field.min.x - 2.0 * logsy_app::ui::sizes::SPACE..=field.min.x + 20.0;
    let mut below: Vec<_> = drawn
        .iter()
        .filter(|(rect, text)| {
            rect.min.y > field.max.y && column.contains(&rect.min.x) && !text.is_empty()
        })
        .collect();
    below.sort_by(|a, b| a.0.min.y.total_cmp(&b.0.min.y));
    below.first().map(|(_, text)| text.clone())
}

#[test]
fn a_check_is_said_under_the_field_it_is_about() {
    let mut window = open_folder();
    click_on(&mut window, "Open files", 0);
    assert_eq!(
        under(&mut window, "Folder").as_deref(),
        Some("Enter the path of a folder.")
    );
    // The folder field has the keyboard again; the most files are three
    // fields below it.
    let folder = window.folder.0.display().to_string();
    window.act(vec![Event::Text(folder)]);
    // Past Browse… and the check box, Change… shows the fields of which
    // files; the most files are the third of them.
    window.act(vec![key(Key::Tab)]);
    window.act(vec![key(Key::Tab)]);
    window.act(vec![key(Key::Tab)]);
    window.act(vec![key(Key::Space)]);
    window.act(vec![key(Key::Tab)]);
    window.act(vec![key(Key::Tab)]);
    window.act(vec![key_with(Key::A, CTRL), Event::Text("many".to_owned())]);
    let limit = "Most files";
    click_on(&mut window, "Open files", 0);
    assert_eq!(
        under(&mut window, limit).as_deref(),
        Some("Enter a whole number of files.")
    );
    assert_ne!(
        under(&mut window, "Folder").as_deref(),
        Some("Enter the path of a folder.")
    );
}

/// In the smallest window, every control of each dialog is in view when Tab
/// reaches it, its buttons included.
#[test]
fn in_the_smallest_window_each_dialog_keeps_its_controls_in_view() {
    use eframe::egui::{Pos2, Rect, vec2};
    use logsy_app::ui::sizes;
    for case in CASES {
        let mut window = (case.open)();
        window.size = vec2(sizes::MIN_WINDOW[0], sizes::MIN_WINDOW[1]);
        let screen = Rect::from_min_size(Pos2::ZERO, window.size);
        let mut reached = Vec::new();
        loop {
            let tree = Tree::of(&window.settle());
            let focus = tree.focus();
            if reached.contains(&focus) {
                break;
            }
            let Some(bounds) = tree.focus_bounds() else {
                panic!("{}: {focus:?} is nowhere", case.title);
            };
            assert!(
                screen.contains_rect(bounds),
                "{}: {focus:?} at {bounds:?}",
                case.title
            );
            reached.push(focus);
            window.send(vec![key(Key::Tab)]);
        }
        assert!(
            reached.iter().any(|(_, name)| name == case.main),
            "{}: Tab never reaches {} in {reached:?}",
            case.title,
            case.main
        );
    }
}
