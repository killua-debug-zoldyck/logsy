use eframe::egui::{Event, EventFilter, Modifiers, MouseWheelUnit, Response, Ui, Vec2};

use super::log_keys::{LogKey, log_key};
use crate::OpenView;
use crate::ui::wheel::{ROWS_PER_NOTCH, notches};

/// Columns for one notch of the wheel with Shift.
const COLUMNS_PER_NOTCH: isize = 8;

/// Parts of a row that the wheel was turned and that are not scrolled yet.
#[derive(Default)]
pub(super) struct ScrollInput {
    rest: Vec2,
    zoom_rest: f32,
}

/// What the mouse and the keys ask of the view in one frame.
#[derive(Debug, Default, PartialEq)]
pub(super) struct Wanted {
    moves: Vec<Move>,
    /// Columns to the right, or left if negative.
    pub(super) columns: isize,
    /// Steps of the font size.
    pub(super) zoom: i32,
}

#[derive(Debug, PartialEq)]
enum Move {
    Rows(i64),
    Pages(i64),
    Start,
    End,
}

impl Wanted {
    /// Whether the user looks for another place.
    pub(super) fn moves(&self) -> bool {
        !self.moves.is_empty() || self.columns != 0
    }

    /// Moves `view` in the order things were asked for.
    pub(super) fn scroll(&self, view: &mut OpenView<'_>) {
        for one in &self.moves {
            let towards_end = match one {
                Move::Rows(count) => {
                    view.rows.scroll_rows(*count);
                    *count > 0
                }
                Move::Pages(count) => {
                    view.rows.scroll_pages(*count);
                    *count > 0
                }
                Move::Start => {
                    view.rows.to_start();
                    false
                }
                Move::End => {
                    view.rows.to_end();
                    true
                }
            };
            view.moved(towards_end);
        }
    }
}

/// Reads the wheel while the pointer is over the view, and the keys while the
/// view has the keyboard.
pub(super) fn read_input(ui: &Ui, response: &Response, state: &mut ScrollInput) -> Wanted {
    let mut wanted = Wanted::default();
    let has_keys = response.has_focus();
    if has_keys {
        // The arrows scroll here; elsewhere egui moves the focus with them.
        let filter = EventFilter {
            horizontal_arrows: true,
            vertical_arrows: true,
            ..EventFilter::default()
        };
        ui.memory_mut(|memory| memory.set_focus_lock_filter(response.id, filter));
    }
    ui.input(|input| {
        for event in &input.events {
            match event {
                Event::MouseWheel {
                    unit,
                    delta,
                    modifiers,
                    ..
                } if response.contains_pointer() => {
                    wheel(*unit, *delta, *modifiers, state, &mut wanted);
                }
                Event::Key {
                    key,
                    pressed: true,
                    modifiers,
                    ..
                } if has_keys => {
                    if let Some(does) = log_key(*key, *modifiers) {
                        press(does, &mut wanted);
                    }
                }
                _ => {}
            }
        }
    });
    wanted
}

fn wheel(
    unit: MouseWheelUnit,
    delta: Vec2,
    modifiers: Modifiers,
    state: &mut ScrollInput,
    wanted: &mut Wanted,
) {
    let Some(notches) = notches(unit, delta) else {
        if !modifiers.ctrl {
            wanted.moves.push(Move::Pages(-delta.y.round() as i64));
        }
        return;
    };
    if modifiers.ctrl {
        state.zoom_rest += notches.y;
        wanted.zoom += state.zoom_rest.trunc() as i32;
        state.zoom_rest = state.zoom_rest.fract();
        return;
    }
    // A wheel has one direction; Shift turns it sideways.
    let notches = if modifiers.shift && notches.x == 0.0 {
        Vec2::new(notches.y, 0.0)
    } else {
        notches
    };
    state.rest -= notches * ROWS_PER_NOTCH;
    let whole = Vec2::new(state.rest.x.trunc(), state.rest.y.trunc());
    state.rest -= whole;
    wanted.columns += whole.x as isize * COLUMNS_PER_NOTCH / ROWS_PER_NOTCH as isize;
    if whole.y != 0.0 {
        wanted.moves.push(Move::Rows(whole.y as i64));
    }
}

fn press(does: LogKey, wanted: &mut Wanted) {
    match does {
        LogKey::Rows(rows) => wanted.moves.push(Move::Rows(rows)),
        LogKey::Pages(pages) => wanted.moves.push(Move::Pages(pages)),
        LogKey::Start => wanted.moves.push(Move::Start),
        LogKey::End => wanted.moves.push(Move::End),
        LogKey::Columns(columns) => wanted.columns += columns,
        LogKey::Zoom(steps) => wanted.zoom += steps,
        // `SelectKeys` does these.
        LogKey::Place(_)
        | LogKey::Extend(_)
        | LogKey::ExtendPages(_)
        | LogKey::SelectAll
        | LogKey::SelectNone => {}
    }
}
