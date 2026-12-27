use eframe::egui::{Key, Modifiers};

use crate::CaretMove;

/// Columns for one press of an arrow key.
const COLUMNS_PER_KEY: isize = 8;

/// What a key does while the log has the keyboard.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LogKey {
    /// Scroll down by so many rows, or up if negative.
    Rows(i64),
    /// Scroll by windows.
    Pages(i64),
    /// Scroll to the first line.
    Start,
    /// Scroll to the last line and stay there.
    End,
    /// Scroll to the right by so many columns, or to the left if negative.
    Columns(isize),
    /// Make the text larger, or smaller if negative.
    Zoom(i32),
    /// Move the marked place, and select nothing.
    Place(CaretMove),
    /// Select up to where the marked place moves.
    Extend(CaretMove),
    /// The same by windows.
    ExtendPages(i64),
    /// Select everything.
    SelectAll,
    /// Select nothing.
    SelectNone,
}

const NONE: Modifiers = Modifiers::NONE;
const CTRL: Modifiers = Modifiers::CTRL;
const SHIFT: Modifiers = Modifiers::SHIFT;
const CTRL_SHIFT: Modifiers = Modifiers::CTRL.plus(Modifiers::SHIFT);

/// Every key of the log. They work only while it has the keyboard, so none
/// takes a key away from typing. Copying (Ctrl + C) is missing: egui makes it
/// an event of its own. The shortcuts that work everywhere are
/// [`shortcuts`](crate::ui::shortcuts), from [`COMMANDS`](crate::ui::COMMANDS).
pub const LOG_KEYS: [(Modifiers, Key, LogKey); 29] = [
    (NONE, Key::ArrowDown, LogKey::Rows(1)),
    (NONE, Key::ArrowUp, LogKey::Rows(-1)),
    (NONE, Key::ArrowRight, LogKey::Columns(COLUMNS_PER_KEY)),
    (NONE, Key::ArrowLeft, LogKey::Columns(-COLUMNS_PER_KEY)),
    (NONE, Key::PageDown, LogKey::Pages(1)),
    (NONE, Key::PageUp, LogKey::Pages(-1)),
    (NONE, Key::Home, LogKey::Start),
    (NONE, Key::End, LogKey::End),
    (CTRL, Key::Home, LogKey::Start),
    (CTRL, Key::End, LogKey::End),
    (CTRL, Key::Plus, LogKey::Zoom(1)),
    // The key of the plus sign without Shift, on many keyboards.
    (CTRL, Key::Equals, LogKey::Zoom(1)),
    (CTRL, Key::Minus, LogKey::Zoom(-1)),
    (CTRL, Key::ArrowDown, LogKey::Place(CaretMove::Lines(1))),
    (CTRL, Key::ArrowUp, LogKey::Place(CaretMove::Lines(-1))),
    (CTRL, Key::ArrowRight, LogKey::Place(CaretMove::Right)),
    (CTRL, Key::ArrowLeft, LogKey::Place(CaretMove::Left)),
    (SHIFT, Key::ArrowDown, LogKey::Extend(CaretMove::Lines(1))),
    (SHIFT, Key::ArrowUp, LogKey::Extend(CaretMove::Lines(-1))),
    (SHIFT, Key::ArrowRight, LogKey::Extend(CaretMove::Right)),
    (SHIFT, Key::ArrowLeft, LogKey::Extend(CaretMove::Left)),
    (SHIFT, Key::PageDown, LogKey::ExtendPages(1)),
    (SHIFT, Key::PageUp, LogKey::ExtendPages(-1)),
    (SHIFT, Key::Home, LogKey::Extend(CaretMove::LineStart)),
    (SHIFT, Key::End, LogKey::Extend(CaretMove::LineEnd)),
    (CTRL_SHIFT, Key::Home, LogKey::Extend(CaretMove::Start)),
    (CTRL_SHIFT, Key::End, LogKey::Extend(CaretMove::End)),
    (CTRL, Key::A, LogKey::SelectAll),
    (NONE, Key::Escape, LogKey::SelectNone),
];

/// What `key` does with exactly these `modifiers`.
pub(super) fn log_key(key: Key, modifiers: Modifiers) -> Option<LogKey> {
    let pressed = (modifiers.ctrl, modifiers.shift, modifiers.alt);
    LOG_KEYS
        .iter()
        .find(|(wanted, wanted_key, _)| {
            *wanted_key == key && (wanted.ctrl, wanted.shift, wanted.alt) == pressed
        })
        .map(|(_, _, does)| *does)
}
