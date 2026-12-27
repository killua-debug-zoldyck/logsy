use eframe::egui::{Event, Response, Ui};

use super::log_keys::{LogKey, log_key};
use crate::{CaretMove, OpenView, Selection};

/// What the keys ask of the selection in one frame.
#[derive(Debug, Default, PartialEq)]
pub(super) struct SelectKeys {
    moves: Vec<KeyMove>,
}

/// What came of the keys.
#[derive(Debug, Default)]
pub(super) struct KeysDone {
    /// The active end moved, so it has to come into view.
    pub(super) moved: bool,
    /// What was selected when the user asked to copy it.
    pub(super) copy: Option<Selection>,
}

#[derive(Debug, PartialEq)]
enum KeyMove {
    Place(CaretMove),
    Extend(CaretMove),
    Pages(i64),
    All,
    Clear,
    Copy,
}

impl SelectKeys {
    /// Reads the keys while the view has the keyboard.
    pub(super) fn read(ui: &Ui, response: &Response) -> Self {
        let mut keys = Self::default();
        if !response.has_focus() {
            return keys;
        }
        ui.input(|input| {
            for event in &input.events {
                match event {
                    Event::Copy => keys.moves.push(KeyMove::Copy),
                    Event::Key {
                        key,
                        pressed: true,
                        modifiers,
                        ..
                    } => {
                        let does = log_key(*key, *modifiers);
                        keys.moves.extend(does.and_then(key_move));
                    }
                    _ => {}
                }
            }
        });
        keys
    }

    /// Does what was asked, in its order.
    pub(super) fn apply(&self, view: &mut OpenView<'_>) -> KeysDone {
        let mut done = KeysDone::default();
        for one in &self.moves {
            match one {
                KeyMove::Place(caret_move) => {
                    view.move_place(*caret_move);
                    done.moved = true;
                }
                KeyMove::Extend(caret_move) => {
                    view.extend_by(*caret_move);
                    done.moved = true;
                }
                KeyMove::Pages(pages) => {
                    let rows = pages.saturating_mul(view.rows.page_rows());
                    view.extend_by(CaretMove::Lines(rows));
                    done.moved = true;
                }
                KeyMove::All => view.select_all(),
                KeyMove::Clear => view.clear_selection(),
                KeyMove::Copy => done.copy = view.selection(),
            }
        }
        done
    }
}

fn key_move(does: LogKey) -> Option<KeyMove> {
    Some(match does {
        LogKey::Place(caret_move) => KeyMove::Place(caret_move),
        LogKey::Extend(caret_move) => KeyMove::Extend(caret_move),
        LogKey::ExtendPages(pages) => KeyMove::Pages(pages),
        LogKey::SelectAll => KeyMove::All,
        LogKey::SelectNone => KeyMove::Clear,
        // `ScrollInput` does these.
        LogKey::Rows(_)
        | LogKey::Pages(_)
        | LogKey::Start
        | LogKey::End
        | LogKey::Columns(_)
        | LogKey::Zoom(_) => return None,
    })
}
