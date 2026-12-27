//! Every command of the window with its menu, its name and its keys. The menu
//! bar, the window's shortcuts and the user guide's table of every key all come from
//! [`COMMANDS`], so that none can have a command the others lack.

use eframe::egui::{Key, KeyboardShortcut, Modifiers};

use crate::command::Action;

/// A menu of the menu bar, in the order they are shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Menu {
    /// Opening, workspaces, tabs and closing Logsy.
    File,
    /// Copying and going to a place.
    Edit,
    /// Tabs, the Events chart and how logs look.
    View,
    /// Searching the log that is shown.
    Search,
    /// How sources are read, the timeline and the Metrics chart.
    Analyze,
    /// Bookmarks and evidence.
    Bookmarks,
    /// The user guide and the keys of the window.
    Help,
}

impl Menu {
    /// The menus, from left to right.
    pub const ALL: [Menu; 7] = [
        Menu::File,
        Menu::Edit,
        Menu::View,
        Menu::Search,
        Menu::Analyze,
        Menu::Bookmarks,
        Menu::Help,
    ];

    /// Its name in the menu bar.
    pub fn title(self) -> &'static str {
        match self {
            Menu::File => "File",
            Menu::Edit => "Edit",
            Menu::View => "View",
            Menu::Search => "Search",
            Menu::Analyze => "Analyze",
            Menu::Bookmarks => "Bookmarks",
            Menu::Help => "Help",
        }
    }
}

/// The keys of a command.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Keys {
    /// Only the menu runs it.
    None,
    /// Anywhere in the window, except behind a dialog.
    Window(KeyboardShortcut),
    /// While the log has the keyboard, which acts on it itself (`LOG_KEYS`).
    Log(KeyboardShortcut),
}

impl Keys {
    /// The keys, if there are any.
    pub fn shortcut(self) -> Option<KeyboardShortcut> {
        match self {
            Keys::Window(keys) | Keys::Log(keys) => Some(keys),
            Keys::None => None,
        }
    }
}

/// A command as the user finds it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Command {
    /// What it does when it runs.
    pub action: Action,
    /// The menu it is in.
    pub menu: Menu,
    /// Its name in the menu.
    pub label: &'static str,
    /// The keys that run it too.
    pub keys: Keys,
    /// What it does, in the words of the user guide's table of every key (`docs/user-guide/keyboard.html`).
    pub does: &'static str,
}

const NONE: Modifiers = Modifiers::NONE;
const CTRL: Modifiers = Modifiers::CTRL;
const SHIFT: Modifiers = Modifiers::SHIFT;
const CTRL_SHIFT: Modifiers = Modifiers::CTRL.plus(Modifiers::SHIFT);

const fn window(modifiers: Modifiers, key: Key) -> Keys {
    Keys::Window(KeyboardShortcut::new(modifiers, key))
}

const fn command(
    action: Action,
    menu: Menu,
    label: &'static str,
    keys: Keys,
    does: &'static str,
) -> Command {
    Command {
        action,
        menu,
        label,
        keys,
        does,
    }
}

/// The commands, menu by menu, in the order of each menu.
pub const COMMANDS: [Command; 32] = [
    command(
        Action::EnterPath,
        Menu::File,
        "Open file…",
        window(CTRL, Key::O),
        "Open a file or folder by its path",
    ),
    command(
        Action::OpenFolder,
        Menu::File,
        "Open folder…",
        window(CTRL_SHIFT, Key::O),
        "Open the files of a folder, with masks",
    ),
    command(
        Action::RecentFiles,
        Menu::File,
        "Recent files",
        window(CTRL, Key::R),
        "Show the list of recent files",
    ),
    command(
        Action::OpenWorkspace,
        Menu::File,
        "Open workspace…",
        window(CTRL, Key::I),
        "Open workspace",
    ),
    command(
        Action::SaveWorkspace,
        Menu::File,
        "Save workspace",
        window(CTRL, Key::S),
        "Save workspace",
    ),
    command(
        Action::SaveAs,
        Menu::File,
        "Save as new workspace…",
        window(CTRL_SHIFT, Key::S),
        "Save as a new workspace",
    ),
    command(
        Action::CloseTab,
        Menu::File,
        "Close tab",
        window(CTRL, Key::W),
        "Close the tab",
    ),
    command(
        Action::ReopenTab,
        Menu::File,
        "Reopen closed tab",
        window(CTRL_SHIFT, Key::T),
        "Bring back the tab closed last",
    ),
    command(
        Action::Exit,
        Menu::File,
        "Exit",
        window(CTRL, Key::Q),
        "Close Logsy",
    ),
    command(
        Action::Copy,
        Menu::Edit,
        "Copy",
        Keys::Log(KeyboardShortcut::new(CTRL, Key::C)),
        "Copy what is selected",
    ),
    command(
        Action::GoTo,
        Menu::Edit,
        "Go to…",
        window(CTRL, Key::G),
        "Go to a line or a byte offset",
    ),
    command(
        Action::NextTab,
        Menu::View,
        "Next tab",
        window(CTRL, Key::Tab),
        "Show the tab to the right",
    ),
    command(
        Action::PreviousTab,
        Menu::View,
        "Previous tab",
        window(CTRL_SHIFT, Key::Tab),
        "Show the tab to the left",
    ),
    command(
        Action::SourcesSidebar,
        Menu::View,
        "Sources sidebar",
        window(CTRL_SHIFT, Key::E),
        "Show or hide the sources sidebar",
    ),
    command(
        Action::Events,
        Menu::View,
        "Events chart",
        window(CTRL, Key::E),
        "Show the Events chart above the log, or give it the keyboard",
    ),
    command(
        Action::HideEvents,
        Menu::View,
        "Hide the Events chart",
        Keys::None,
        "Hide the Events chart",
    ),
    command(
        Action::Highlights,
        Menu::View,
        "Highlights…",
        Keys::None,
        "Highlight rules, for all logs",
    ),
    command(
        Action::ReaderSettings,
        Menu::View,
        "Reader settings…",
        window(CTRL, Key::Comma),
        "Reader settings: the log font, its size, the line spacing and wrapping",
    ),
    command(
        Action::Find,
        Menu::Search,
        "Find…",
        window(CTRL, Key::F),
        "Go to the search field",
    ),
    command(
        Action::NextMatch,
        Menu::Search,
        "Next match",
        window(NONE, Key::F3),
        "Go to the next match",
    ),
    command(
        Action::PreviousMatch,
        Menu::Search,
        "Previous match",
        window(SHIFT, Key::F3),
        "Go to the match before",
    ),
    command(
        Action::SourceReading,
        Menu::Analyze,
        "How sources are read…",
        Keys::None,
        "Choose how each file is read over time",
    ),
    command(
        Action::Timeline,
        Menu::Analyze,
        "Timeline",
        window(CTRL, Key::T),
        "Show the timeline of the open files",
    ),
    command(
        Action::Metrics,
        Menu::Analyze,
        "Metrics chart",
        window(CTRL, Key::L),
        "Show the Metrics chart of the open files",
    ),
    command(
        Action::Moment,
        Menu::Analyze,
        "Same moment in other files",
        window(CTRL, Key::M),
        "Show the moment of the marked event in the other files",
    ),
    command(
        Action::ToggleBookmark,
        Menu::Bookmarks,
        "Set or remove bookmark",
        window(CTRL, Key::F2),
        "Set or remove the bookmark of the marked line",
    ),
    command(
        Action::NextBookmark,
        Menu::Bookmarks,
        "Next bookmark",
        window(NONE, Key::F2),
        "Go to the next bookmark",
    ),
    command(
        Action::PreviousBookmark,
        Menu::Bookmarks,
        "Previous bookmark",
        window(SHIFT, Key::F2),
        "Go to the bookmark before",
    ),
    command(
        Action::Bookmarks,
        Menu::Bookmarks,
        "Bookmark list",
        window(CTRL, Key::B),
        "Show the list of bookmarks",
    ),
    command(
        Action::ExportEvidence,
        Menu::Bookmarks,
        "Export evidence…",
        Keys::None,
        "Export bookmarks and their lines as evidence",
    ),
    command(
        Action::UserGuide,
        Menu::Help,
        "User guide…",
        window(NONE, Key::F1),
        "Open the user guide",
    ),
    command(
        Action::KeyboardShortcuts,
        Menu::Help,
        "Keyboard shortcuts",
        Keys::None,
        "Show the keys of the window",
    ),
];

/// The command that runs `action`.
pub fn command_of(action: Action) -> Option<&'static Command> {
    COMMANDS.iter().find(|command| command.action == action)
}

/// Every shortcut that acts anywhere in the window, with its action and what
/// it does.
///
/// Those with Shift come first: egui takes Ctrl + T for Ctrl + Shift + T too.
pub fn shortcuts() -> impl Iterator<Item = (KeyboardShortcut, Action, &'static str)> {
    let window = |shift: bool| {
        COMMANDS
            .iter()
            .filter_map(move |command| match command.keys {
                Keys::Window(keys) if keys.modifiers.shift == shift => {
                    Some((keys, command.action, command.does))
                }
                Keys::Window(_) | Keys::None | Keys::Log(_) => None,
            })
    };
    window(true).chain(window(false))
}
