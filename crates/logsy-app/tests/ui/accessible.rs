//! What screen readers and keyboard users get, from the AccessKit tree
//! and from made-up keys. No screen reader is involved.

use eframe::egui::accesskit::{Live, Node, NodeId, Role, TreeUpdate};
use eframe::egui::{Color32, Event, FullOutput, Key, Modifiers, Rect, Shape, pos2};
use logsy_app::ui::{LOG_KEYS, NEUTRAL_VIOLET, shortcuts, sizes};

use crate::log_window::{Window, key, key_with, lines, rows};

const CTRL: Modifiers = Modifiers::CTRL;
const SHIFT: Modifiers = Modifiers::SHIFT;

pub struct Tree(TreeUpdate);

impl Tree {
    pub fn of(output: &FullOutput) -> Self {
        match &output.platform_output.accesskit_update {
            Some(update) => Self(update.clone()),
            None => panic!("there is no tree"),
        }
    }

    pub fn node(&self, id: NodeId) -> &Node {
        match self.0.nodes.iter().find(|(other, _)| *other == id) {
            Some((_, node)) => node,
            None => panic!("{id:?} is missing"),
        }
    }

    /// Every node of a role, in the order a reader comes to them.
    pub fn all(&self, role: Role) -> Vec<&Node> {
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

    pub fn one(&self, role: Role) -> &Node {
        match self.all(role)[..] {
            [node] => node,
            ref nodes => panic!("{} of {role:?}", nodes.len()),
        }
    }

    /// The role and the name of what has the keyboard.
    /// Where the control with the keyboard is, if it is drawn.
    pub fn focus_bounds(&self) -> Option<Rect> {
        let bounds = self.node(self.0.focus).bounds()?;
        Some(Rect::from_min_max(
            pos2(bounds.x0 as f32, bounds.y0 as f32),
            pos2(bounds.x1 as f32, bounds.y1 as f32),
        ))
    }

    pub fn focus(&self) -> (Role, String) {
        let node = self.node(self.0.focus);
        (node.role(), name(node))
    }

    /// The item of the log that the keyboard is at.
    fn active_line(&self) -> Option<String> {
        let id = self.one(Role::ListBox).active_descendant()?;
        Some(name(self.node(id)))
    }
}

pub fn name(node: &Node) -> String {
    node.label().unwrap_or_default().to_owned()
}

pub fn spoken(mut window: Window) -> Window {
    window.ctx.enable_accesskit();
    window.settle();
    window
}

pub fn tree(window: &mut Window) -> Tree {
    Tree::of(&window.settle())
}

#[test]
fn the_log_is_a_list_of_the_lines_in_view() {
    let mut window = spoken(Window::showing(&lines(500)));
    let shown = rows(&window.settle());
    let tree = tree(&mut window);
    let log = tree.one(Role::ListBox);
    assert_eq!(name(log), "Log app.log");
    assert_eq!(log.size_of_set(), Some(500), "the others are counted");
    let described = format!("Lines 1 to {} of 500, paused", shown.len());
    assert_eq!(log.description(), Some(described.as_str()));
    let items = tree.all(Role::ListBoxOption);
    assert_eq!(items.len(), shown.len());
    for (index, item) in items.iter().enumerate() {
        let line = index + 1;
        assert_eq!(name(item), format!("Line {line}: line {line}"));
        assert_eq!(item.position_in_set(), Some(index));
        assert_eq!(item.is_selected(), Some(false));
        assert!(item.bounds().is_some_and(|bounds| bounds.height() > 10.0));
    }
}

#[test]
fn hostile_empty_and_endless_lines_are_spoken_safely() {
    let mut contents = b"\x1b[31m\x00\n\n".to_vec();
    contents.extend([b'x'; 20_000]);
    contents.push(b'\n');
    let mut window = spoken(Window::showing(&contents));
    let tree = tree(&mut window);
    let items: Vec<String> = tree
        .all(Role::ListBoxOption)
        .into_iter()
        .map(name)
        .collect();
    assert_eq!(items[0], "Line 1: ESC[31mNUL");
    assert_eq!(items[1], "Line 2: empty");
    assert!(items[2].ends_with("x, and more") && items[2].len() < 1_100);
}

#[test]
fn moving_the_place_moves_the_active_line() {
    let mut window = spoken(Window::showing(&lines(500)));
    assert_eq!(tree(&mut window).active_line(), None, "nothing is marked");
    window.act(vec![key_with(Key::ArrowDown, CTRL)]);
    assert_eq!(
        tree(&mut window).active_line().as_deref(),
        Some("Line 2: line 2")
    );
    for _ in 0..50 {
        window.act(vec![key_with(Key::ArrowDown, CTRL)]);
    }
    let moved = tree(&mut window);
    assert_eq!(moved.active_line().as_deref(), Some("Line 52: line 52"));
    assert_eq!(
        moved.focus().0,
        Role::ListBox,
        "the list keeps the keyboard"
    );
    let selected = |tree: &Tree| {
        let items = tree.all(Role::ListBoxOption);
        items
            .iter()
            .filter(|item| item.is_selected() == Some(true))
            .count()
    };
    assert_eq!(selected(&moved), 0, "moving selects nothing");
    window.act(vec![key_with(Key::ArrowUp, SHIFT)]);
    window.act(vec![key_with(Key::ArrowUp, SHIFT)]);
    let moved = tree(&mut window);
    assert_eq!(moved.active_line().as_deref(), Some("Line 50: line 50"));
    assert_eq!(selected(&moved), 2);
}

#[test]
fn lines_that_arrive_announce_nothing() {
    let mut window = Window::new();
    let path = window.log("app.log", &lines(500));
    window.main.open(&[path]);
    let mut window = spoken(window);
    let before = tree(&mut window);
    assert!(
        before
            .one(Role::ListBox)
            .description()
            .is_some_and(|text| text.contains("following"))
    );
    crate::live::append(&window, &lines(300));
    crate::live::wait_for(&mut window, "800 lines");
    let after = tree(&mut window);
    assert_eq!(after.one(Role::ListBox).size_of_set(), Some(800));
    assert_eq!(after.active_line(), None);
    assert_eq!(after.0.focus, before.0.focus);
    let is_live =
        |node: &&(NodeId, Node)| matches!(node.1.live(), Some(Live::Polite | Live::Assertive));
    assert_eq!(after.0.nodes.iter().filter(is_live).count(), 0);
}

#[test]
fn what_happens_to_a_file_is_announced_once() {
    let mut window = spoken(Window::showing(b"old\n"));
    let path = window.folder.0.join("app.log");
    crate::support::must(std::fs::rename(&path, window.folder.0.join("app.log.1")));
    crate::support::must(std::fs::write(&path, "new\n"));
    crate::live::wait_for(&mut window, "rotated or replaced");
    let tree = tree(&mut window);
    let nodes = tree.0.nodes.iter().map(|(_, node)| node);
    let live: Vec<_> = nodes
        .filter(|node| node.live() == Some(Live::Polite))
        .map(|node| node.value().unwrap_or_default().to_owned())
        .collect();
    assert_eq!(live.len(), 1);
    assert!(live[0].contains("rotated"), "{live:?}");
}

/// The texts that are said when they appear, also inside of something that is
/// announced as a whole.
fn announced(tree: &Tree) -> Vec<String> {
    fn collect(tree: &Tree, id: NodeId, is_live: bool, found: &mut Vec<String>) {
        let node = tree.node(id);
        let is_live = node.live().map_or(is_live, |live| live != Live::Off);
        if let Some(text) = node.value().filter(|_| is_live) {
            found.push(text.to_owned());
        }
        for child in node.children() {
            collect(tree, *child, is_live, found);
        }
    }
    let mut found = Vec::new();
    if let Some(info) = &tree.0.tree {
        collect(tree, info.root, false, &mut found);
    }
    found
}

#[test]
fn messages_and_the_answer_of_the_dialog_are_announced() {
    let mut window = spoken(Window::showing(b"a\xffb\n"));
    window.act(vec![key_with(Key::A, CTRL)]);
    window.send(vec![Event::Copy]);
    crate::live::wait_for(&mut window, "replaced by U+FFFD");
    let said = announced(&tree(&mut window));
    assert!(said.iter().any(|text| text.contains("U+FFFD")), "{said:?}");

    window.act(vec![key_with(Key::G, CTRL)]);
    window.act(vec![Event::Text("7".to_owned())]);
    window.act(vec![key(Key::Enter)]);
    let said = announced(&tree(&mut window));
    let reason = "The last line of the file is 1.".to_owned();
    assert!(said.contains(&reason), "{said:?}");
}

#[test]
fn tabs_fields_buttons_and_scroll_bars_have_roles_and_names() {
    let mut window = Window::showing(&lines(500));
    let other = window.log("other.log", b"other");
    window.main.open(&[other]);
    let mut window = spoken(window);
    let tree = tree(&mut window);
    let lists: Vec<_> = tree.all(Role::TabList).into_iter().map(name).collect();
    // The panel below the log is drawn first, to keep its room.
    assert_eq!(lists, ["Lists", "Open files"]);
    let tabs = tree.all(Role::Tab);
    let tabs: Vec<_> = tabs
        .iter()
        .map(|tab| (name(tab), tab.is_selected()))
        .collect();
    assert_eq!(
        tabs,
        [
            ("Matches".to_owned(), Some(true)),
            ("Bookmarks".to_owned(), Some(false)),
            ("Chart records".to_owned(), Some(false)),
            ("app.log".to_owned(), Some(false)),
            ("other.log".to_owned(), Some(true)),
        ]
    );
    let menus: Vec<_> = tree.all(Role::MenuItem).into_iter().map(name).collect();
    let titles = [
        "File",
        "Edit",
        "View",
        "Search",
        "Analyze",
        "Bookmarks",
        "Help",
    ];
    assert_eq!(menus, titles);
    let buttons: Vec<_> = tree.all(Role::Button).into_iter().map(name).collect();
    for expected in [
        "Close app.log",
        "Close other.log",
        "Following",
        "Highlights",
        "Reader settings",
    ] {
        assert!(
            buttons.iter().any(|button| button == expected),
            "{expected}: {buttons:?}"
        );
    }
    let bars: Vec<_> = tree.all(Role::ScrollBar).into_iter().map(name).collect();
    assert!(bars.contains(&"Place in the file".to_owned()), "{bars:?}");

    window.act(vec![key_with(Key::O, CTRL)]);
    let tree = self::tree(&mut window);
    assert_eq!(
        tree.focus(),
        (
            Role::TextInput,
            "Path of a file or folder to open".to_owned()
        )
    );
    assert_eq!(name(tree.one(Role::Dialog)), "Open a file or folder");
    window.act(vec![key(Key::Escape)]);

    window.act(vec![key_with(Key::G, CTRL)]);
    let tree = self::tree(&mut window);
    assert_eq!(
        tree.focus(),
        (Role::TextInput, "Line number, from 1".to_owned())
    );
    assert_eq!(name(tree.one(Role::Dialog)), "Go to");
}

#[test]
fn the_scroll_bar_says_where_it_is() {
    let mut window = spoken(Window::showing(&lines(500)));
    let at = |window: &mut Window| {
        let tree = tree(window);
        let bars = tree.all(Role::ScrollBar);
        let bar = bars.iter().find(|bar| name(bar) == "Place in the file");
        bar.and_then(|bar| bar.numeric_value())
    };
    assert_eq!(at(&mut window), Some(0.0));
    window.act(vec![key(Key::End)]);
    assert_eq!(at(&mut window), Some(100.0));
}

pub fn luminance(color: Color32) -> f32 {
    let channel = |value: u8| (f32::from(value) / 255.0).powf(2.2);
    0.2126 * channel(color.r()) + 0.7152 * channel(color.g()) + 0.0722 * channel(color.b())
}

/// Whether a line is drawn in or around `bounds` that stands out from what is
/// filled there.
pub fn has_visible_mark(output: &FullOutput, bounds: Rect) -> bool {
    let mut fill = NEUTRAL_VIOLET.surface;
    let mut marks = Vec::new();
    for clipped in &output.shapes {
        let Shape::Rect(shape) = &clipped.shape else {
            continue;
        };
        if shape.rect.expand(1.0).contains_rect(bounds) && shape.fill.a() == 255 {
            fill = shape.fill;
        }
        let is_around = bounds.expand(4.0).contains_rect(shape.rect)
            && shape.rect.expand(8.0).contains_rect(bounds);
        if is_around && shape.stroke.width >= sizes::FOCUS_LINE {
            marks.push(shape.stroke.color);
        }
    }
    marks.iter().any(|mark| {
        let (a, b) = (luminance(*mark), luminance(fill));
        (a.max(b) + 0.05) / (a.min(b) + 0.05) >= 3.0
    })
}

/// The controls that Tab reaches, until one comes again. Each must show that
/// it has the keyboard.
pub fn reached_by_tab(window: &mut Window) -> Vec<(Role, String)> {
    let mut reached = Vec::new();
    loop {
        let output = window.settle();
        let tree = Tree::of(&output);
        let focus = tree.focus();
        if reached.contains(&focus) {
            return reached;
        }
        let Some(bounds) = tree.focus_bounds() else {
            panic!("{focus:?} is nowhere");
        };
        assert!(has_visible_mark(&output, bounds), "{focus:?} shows no mark");
        reached.push(focus);
        window.send(vec![key(Key::Tab)]);
    }
}

pub fn assert_reached(reached: &[(Role, String)], expected: &[(Role, &str)]) {
    let reached: Vec<_> = reached
        .iter()
        .map(|(role, name)| (*role, name.as_str()))
        .collect();
    for control in expected {
        assert!(
            reached.contains(control),
            "{control:?} is not in {reached:?}"
        );
    }
    assert_eq!(reached.len(), expected.len(), "{reached:?}");
}

#[test]
fn tab_reaches_every_control_and_shows_where_it_is() {
    let mut window = Window::showing(&lines(500));
    let other = window.log("other.log", &lines(500));
    window.main.open(&[other]);
    let mut window = spoken(window);
    window.act(vec![key_with(Key::A, CTRL)]);
    let expected = [
        (Role::ListBox, "Log other.log"),
        (Role::Tab, "Matches"),
        (Role::Tab, "Bookmarks"),
        (Role::Tab, "Chart records"),
        (Role::TextInput, "Text to search for"),
        (Role::Button, "Match case"),
        (Role::Button, "Whole word"),
        (Role::Button, "Regex"),
        (Role::Button, "Search"),
        (Role::MenuItem, "File"),
        (Role::MenuItem, "Edit"),
        (Role::MenuItem, "View"),
        (Role::MenuItem, "Search"),
        (Role::MenuItem, "Analyze"),
        (Role::MenuItem, "Bookmarks"),
        (Role::MenuItem, "Help"),
        (Role::Tab, "app.log"),
        (Role::Button, "Close app.log"),
        (Role::Tab, "other.log"),
        (Role::Button, "Close other.log"),
        (Role::Button, "Following"),
        (Role::Button, "Highlights"),
        (Role::Button, "Reader settings"),
    ];
    assert_reached(&reached_by_tab(&mut window), &expected);
}

fn search(window: &mut Window, text: &str) {
    window.act(vec![key_with(Key::F, CTRL)]);
    window.act(vec![Event::Text(text.to_owned())]);
    window.act(vec![key(Key::Enter)]);
}

#[test]
fn tab_reaches_every_control_of_a_search() {
    let mut window = spoken(Window::showing(&lines(500)));
    search(&mut window, "line 4");
    let expected = [
        (Role::TextInput, "Text to search for"),
        (Role::Button, "Clear the search text"),
        (Role::Button, "Match case"),
        (Role::Button, "Whole word"),
        (Role::Button, "Regex"),
        (Role::Button, "Search"),
        (Role::Button, "Previous match"),
        (Role::Button, "Next match"),
        (Role::ListBox, "Log app.log"),
        (Role::Tab, "Matches"),
        (Role::Tab, "Bookmarks"),
        (Role::Tab, "Chart records"),
        (Role::ListBox, "Matches"),
        (Role::Splitter, "Height of the list"),
        (Role::MenuItem, "File"),
        (Role::MenuItem, "Edit"),
        (Role::MenuItem, "View"),
        (Role::MenuItem, "Search"),
        (Role::MenuItem, "Analyze"),
        (Role::MenuItem, "Bookmarks"),
        (Role::MenuItem, "Help"),
        (Role::Tab, "app.log"),
        (Role::Button, "Close app.log"),
        (Role::Button, "Follow"),
        (Role::Button, "Highlights"),
        (Role::Button, "Reader settings"),
    ];
    assert_reached(&reached_by_tab(&mut window), &expected);
}

#[test]
fn bookmarks_are_spoken_in_the_log_and_in_their_list() {
    let mut window = spoken(Window::showing(&lines(500)));
    window.act(vec![key_with(Key::ArrowDown, CTRL)]);
    window.act(vec![key_with(Key::F2, CTRL)]);
    let active = tree(&mut window).active_line();
    assert_eq!(active.as_deref(), Some("Line 2, bookmark: line 2"));
    window.act(vec![key_with(Key::B, CTRL)]);
    let tree = tree(&mut window);
    assert_eq!(tree.focus(), (Role::ListBox, "Bookmarks".to_owned()));
    let items = tree.all(Role::ListBoxOption);
    let items: Vec<_> = items.into_iter().map(name).collect();
    assert!(items.contains(&"app.log, line 2, current: line 2".to_owned()));
}

#[test]
fn messages_about_bookmarks_are_announced() {
    let mut window = spoken(Window::showing(&lines(500)));
    window.act(vec![key(Key::F2)]);
    let said = announced(&tree(&mut window));
    let expected = "This file has no bookmark to go to";
    assert!(said.iter().all(|text| text == expected) && !said.is_empty());
}

#[test]
fn the_results_are_a_list_and_moving_in_it_is_announced() {
    let mut window = spoken(Window::showing(&lines(500)));
    search(&mut window, "line 4");
    let results = |window: &mut Window| {
        let tree = tree(window);
        let lists = tree.all(Role::ListBox);
        let list = lists.iter().find(|list| name(list) == "Matches");
        let list = list.map(|list| {
            let active = list.active_descendant().map(|id| name(tree.node(id)));
            (list.size_of_set(), active)
        });
        list.unwrap_or_default()
    };
    // 4, 40 to 49 and 400 to 499.
    let first = Some("Line 4: line 4".to_owned());
    assert_eq!(results(&mut window), (Some(111), first));
    while tree(&mut window).focus() != (Role::ListBox, "Matches".to_owned()) {
        window.send(vec![key(Key::Tab)]);
    }
    window.act(vec![key(Key::ArrowDown)]);
    let second = Some("Line 40: line 40".to_owned());
    assert_eq!(results(&mut window), (Some(111), second));
}

#[test]
fn the_end_of_a_search_is_announced_but_not_its_progress() {
    let reading = crate::support::must(logsy_search::SearchConfig::new(1, 1_000));
    let window = Window::with_config(logsy_app::WorkbenchConfig {
        search: logsy_app::SearchLimits {
            reading,
            ..Default::default()
        },
        ..Default::default()
    });
    let mut contents = b"a hit\n".to_vec();
    contents.extend(b"line\n".repeat(400_000));
    let mut window = spoken(window.then_showing(&contents));
    window.act(vec![key_with(Key::F, CTRL)]);
    window.act(vec![Event::Text("hit".to_owned())]);
    let mut output = window.send(vec![key(Key::Enter)]);
    let mut running = 0;
    while !crate::support::all_text(&output).contains("so far") {
        output = window.send(Vec::new());
    }
    while crate::support::all_text(&output).contains("so far") {
        assert_eq!(announced(&Tree::of(&output)), Vec::<String>::new());
        running += 1;
        output = window.send(Vec::new());
    }
    assert!(running > 10, "it ended after {running} frames");
    let said = announced(&tree(&mut window));
    assert!(!said.is_empty());
    assert!(said.iter().all(|text| text == "1 match"), "{said:?}");
}

#[test]
fn a_tab_is_closed_by_keys_and_the_log_gets_the_keyboard_back() {
    let mut window = Window::showing(&lines(500));
    let other = window.log("other.log", &lines(500));
    window.main.open(&[other]);
    let mut window = spoken(window);
    while tree(&mut window).focus().1 != "Close other.log" {
        window.send(vec![key(Key::Tab)]);
    }
    window.act(vec![key(Key::Space)]);
    assert_eq!(window.main.workbench().session().tabs().len(), 1);
    assert_eq!(tree(&mut window).focus().1, "Log app.log");
    let shown = window.act(vec![key(Key::End)]);
    assert_eq!(shown.last().map(|row| row.0), Some(500));
}

#[test]
fn keys_change_the_size_of_the_text() {
    let mut window = Window::showing(&lines(500));
    let before = window.main.log().font_size();
    window.act(vec![key_with(Key::Plus, CTRL), key_with(Key::Equals, CTRL)]);
    assert_eq!(window.main.log().font_size(), before + 2.0);
    window.act(vec![key_with(Key::Minus, CTRL)]);
    assert_eq!(window.main.log().font_size(), before + 1.0);
}

#[test]
fn no_key_means_two_things_and_none_is_taken_from_typing() {
    for (index, (modifiers, key, _)) in LOG_KEYS.iter().enumerate() {
        let again = LOG_KEYS[index + 1..].iter();
        assert!(
            !again
                .clone()
                .any(|(other, again, _)| (other, again) == (modifiers, key))
        );
        let mut everywhere = shortcuts().map(|(shortcut, ..)| shortcut);
        assert!(!everywhere.any(|one| (&one.modifiers, &one.logical_key) == (modifiers, key)));
    }
    // In a text field the keys of the log move and select in the field.
    let mut window = Window::showing(&lines(500));
    window.act(vec![key_with(Key::O, CTRL)]);
    window.act(vec![Event::Text("abc".to_owned())]);
    for (modifiers, key, _) in LOG_KEYS {
        // Escape leaves the field.
        if key != Key::Escape {
            window.act(vec![key_with(key, modifiers)]);
        }
    }
    let view = window.main.workbench_mut().view();
    assert!(view.is_some_and(|view| view.selection().is_none() && view.rows.top().line == Some(1)));
}
