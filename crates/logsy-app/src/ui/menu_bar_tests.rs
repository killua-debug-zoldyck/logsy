//! The menu bar without a mouse: F10 goes to it, arrows move between menus and
//! items, Enter runs an item, Escape closes and gives the keyboard back, and a
//! screen reader hears menus and their items. A small bar of two menus stands
//! for the window's, so that only the bar's own behaviour is tested here.

use eframe::egui::accesskit::{HasPopup, Node, NodeId, Role, TreeUpdate};
use eframe::egui::{
    CentralPanel, Context, Event, FullOutput, Id, Key, Modifiers, RawInput, Rect, TextEdit, pos2,
    vec2,
};

use super::menu_bar::{MenuItem, show_menu_bar};
use super::{NEUTRAL_VIOLET, Palette, apply_tokens};

const TITLES: [&str; 2] = ["File", "View"];

/// A window with the bar above a text field, which has the keyboard at first.
struct Window {
    ctx: Context,
    palette: Palette,
    note: String,
    /// The items run, in order.
    ran: Vec<&'static str>,
    /// Whether Escape was left for what is below the bar in the last frame.
    escape_below: bool,
}

impl Window {
    fn new() -> Self {
        let ctx = Context::default();
        apply_tokens(&ctx, &NEUTRAL_VIOLET);
        ctx.enable_accesskit();
        let mut window = Self {
            ctx,
            palette: NEUTRAL_VIOLET,
            note: String::new(),
            ran: Vec::new(),
            escape_below: false,
        };
        window.settle();
        window
            .ctx
            .memory_mut(|memory| memory.request_focus(note_id()));
        window.settle();
        window
    }

    fn frame(&mut self, events: Vec<Event>) -> FullOutput {
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(800.0, 600.0))),
            events,
            ..Default::default()
        };
        let Self {
            ctx,
            palette,
            note,
            ran,
            escape_below,
        } = self;
        let ctx = ctx.clone();
        let mut output = ctx.run_ui(input, |ui| {
            show_menu_bar(ui, palette, &TITLES, |menu, ui| {
                let items: &[(&'static str, Option<&str>)] = match menu {
                    0 => &[
                        ("Open", None),
                        ("Save", Some("Nothing to save yet")),
                        ("Exit", None),
                    ],
                    // The first item cannot run.
                    _ => &[("Wrap", Some("No log is shown")), ("Zoom", None)],
                };
                for (label, why_not) in items {
                    let item = MenuItem {
                        label,
                        shortcut: (*label == "Open").then_some("Ctrl+O"),
                        unavailable: *why_not,
                        checked: None,
                    };
                    if item.show(ui, palette) {
                        ran.push(label);
                    }
                }
            });
            *escape_below = ui.input(|input| input.key_pressed(Key::Escape));
            CentralPanel::default().show(ui, |ui| {
                ui.add(TextEdit::singleline(note).id(note_id()));
            });
        });
        output.textures_delta.clear();
        output
    }

    /// Runs frames until nothing more is asked for.
    fn settle(&mut self) -> FullOutput {
        let mut output = self.frame(Vec::new());
        for _ in 0..8 {
            output = self.frame(Vec::new());
        }
        output
    }

    fn press(&mut self, key: Key) -> Tree {
        self.frame(vec![Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        }]);
        Tree(match self.settle().platform_output.accesskit_update {
            Some(update) => update,
            None => panic!("there is no tree"),
        })
    }
}

fn note_id() -> Id {
    Id::unique("note below the bar")
}

struct Tree(TreeUpdate);

impl Tree {
    fn node(&self, id: NodeId) -> &Node {
        match self.0.nodes.iter().find(|(other, _)| *other == id) {
            Some((_, node)) => node,
            None => panic!("{id:?} is missing"),
        }
    }

    fn all(&self, role: Role) -> Vec<&Node> {
        let root = self.0.tree.as_ref().map(|tree| tree.root);
        let mut found = Vec::new();
        let mut left: Vec<NodeId> = root.into_iter().collect();
        while let Some(id) = left.pop() {
            let node = self.node(id);
            if node.role() == role {
                found.push(node);
            }
            left.extend(node.children().iter().rev());
        }
        found
    }

    /// The nodes of a role somewhere inside `node`, in the order a reader
    /// comes to them.
    fn inside(&self, node: &Node, role: Role) -> Vec<&Node> {
        let mut found = Vec::new();
        let mut left: Vec<NodeId> = node.children().iter().rev().copied().collect();
        while let Some(id) = left.pop() {
            let node = self.node(id);
            if node.role() == role {
                found.push(node);
            }
            left.extend(node.children().iter().rev());
        }
        found
    }

    fn named(&self, role: Role, name: &str) -> &Node {
        let found = self.all(role);
        match found.into_iter().find(|node| node.label() == Some(name)) {
            Some(node) => node,
            None => panic!("no {role:?} called {name}"),
        }
    }

    fn focus(&self) -> (Role, String) {
        let node = self.node(self.0.focus);
        (node.role(), node.label().unwrap_or_default().to_owned())
    }

    /// The names of the menus that are open.
    fn open(&self) -> Vec<String> {
        let menus = self.all(Role::Menu);
        let names = menus
            .into_iter()
            .map(|node| node.label().unwrap_or_default());
        names.map(str::to_owned).collect()
    }
}

fn item(name: &str) -> (Role, String) {
    (Role::MenuItem, name.to_owned())
}

#[test]
fn f10_gives_the_keyboard_to_the_first_menu() {
    let mut window = Window::new();
    let tree = window.press(Key::F10);
    assert_eq!(tree.focus(), item("File"));
    assert!(tree.open().is_empty(), "F10 opens no menu by itself");
}

#[test]
fn down_and_enter_open_a_menu_at_its_first_item() {
    for key in [Key::ArrowDown, Key::Enter] {
        let mut window = Window::new();
        window.press(Key::F10);
        let tree = window.press(key);
        assert_eq!(tree.open(), ["File"], "{key:?}");
        assert_eq!(tree.focus(), item("Open"), "{key:?}");
    }
}

#[test]
fn arrows_move_between_the_items_and_skip_one_that_cannot_run() {
    let mut window = Window::new();
    window.press(Key::F10);
    window.press(Key::ArrowDown);
    assert_eq!(window.press(Key::ArrowDown).focus(), item("Exit"));
    assert_eq!(window.press(Key::ArrowUp).focus(), item("Open"));
}

#[test]
fn left_and_right_move_between_the_menus() {
    let mut window = Window::new();
    window.press(Key::F10);
    // On the titles, before a menu is open.
    assert_eq!(window.press(Key::ArrowRight).focus(), item("View"));
    assert_eq!(window.press(Key::ArrowLeft).focus(), item("File"));
    window.press(Key::ArrowDown);
    let tree = window.press(Key::ArrowRight);
    assert_eq!(tree.open(), ["View"]);
    // Its first item cannot run, so the keyboard goes to the next.
    assert_eq!(tree.focus(), item("Zoom"));
    // Past the last menu comes the first.
    let tree = window.press(Key::ArrowRight);
    assert_eq!(tree.open(), ["File"]);
    assert_eq!(tree.focus(), item("Open"));
}

#[test]
fn enter_runs_the_item_and_gives_the_keyboard_back() {
    let mut window = Window::new();
    window.press(Key::F10);
    window.press(Key::ArrowDown);
    window.press(Key::ArrowDown);
    let tree = window.press(Key::Enter);
    assert_eq!(window.ran, ["Exit"]);
    assert!(tree.open().is_empty());
    assert_eq!(tree.focus().0, Role::TextInput);
}

#[test]
fn escape_closes_the_menu_and_gives_the_keyboard_back() {
    let mut window = Window::new();
    window.press(Key::F10);
    window.press(Key::ArrowDown);
    let tree = window.press(Key::Escape);
    assert!(tree.open().is_empty());
    assert_eq!(tree.focus().0, Role::TextInput);
    assert!(window.ran.is_empty());
}

#[test]
fn escape_that_closes_a_menu_does_nothing_below_it() {
    let mut window = Window::new();
    window.press(Key::F10);
    window.press(Key::ArrowDown);
    window.frame(vec![Event::Key {
        key: Key::Escape,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    }]);
    assert!(!window.escape_below);
    // Escape with the keyboard below the bar is left alone.
    window.settle();
    window.frame(vec![Event::Key {
        key: Key::Escape,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    }]);
    assert!(window.escape_below);
}

#[test]
fn escape_on_a_title_and_f10_again_give_the_keyboard_back() {
    for key in [Key::Escape, Key::F10] {
        let mut window = Window::new();
        window.press(Key::F10);
        assert_eq!(window.press(key).focus().0, Role::TextInput, "{key:?}");
        // From an open menu too.
        window.press(Key::F10);
        window.press(Key::ArrowDown);
        let tree = window.press(key);
        assert!(tree.open().is_empty(), "{key:?}");
        assert_eq!(tree.focus().0, Role::TextInput, "{key:?}");
    }
}

#[test]
fn a_screen_reader_hears_a_menu_bar_its_menus_and_their_items() {
    let mut window = Window::new();
    let tree = window.press(Key::F10);
    let bar = tree.all(Role::MenuBar);
    assert_eq!(bar.len(), 1);
    let titles: Vec<_> = bar[0].children().iter().map(|id| tree.node(*id)).collect();
    let names: Vec<_> = titles.iter().map(|node| node.label()).collect();
    assert_eq!(names, [Some("File"), Some("View")]);
    for title in titles {
        assert_eq!(title.role(), Role::MenuItem);
        assert_eq!(title.has_popup(), Some(HasPopup::Menu));
        assert_eq!(title.is_expanded(), Some(false));
        assert_eq!(title.toggled(), None);
    }
    let tree = window.press(Key::ArrowDown);
    assert_eq!(tree.named(Role::MenuItem, "File").is_expanded(), Some(true));
    let menu = tree.named(Role::Menu, "File");
    let items = tree.inside(menu, Role::MenuItem);
    let names: Vec<_> = items
        .iter()
        .map(|node| (node.role(), node.label()))
        .collect();
    assert_eq!(
        names,
        [
            (Role::MenuItem, Some("Open")),
            (Role::MenuItem, Some("Save")),
            (Role::MenuItem, Some("Exit")),
        ]
    );
    assert_eq!(items[0].keyboard_shortcut(), Some("Ctrl+O"));
    let save = items[1];
    assert!(save.is_disabled());
    assert_eq!(save.description(), Some("Nothing to save yet"));
}
