//! What the keys and the pointer do to a chart: choose a bucket or a
//! stretch, zoom about the cursor and pan. The view follows the cursor.

use eframe::egui::{Event, EventFilter, Key, Modifiers, Response, Ui};

use crate::{ChartSelection, ChartWindow};

/// Reads the keys of a plot that has the keyboard, and not those of the
/// frame in which it gets it: those were for what had it. A dialog takes the
/// keyboard, so none acts behind one. Returns whether anything changed.
pub(super) fn read_keys(
    ui: &Ui,
    response: &Response,
    window: &mut ChartWindow,
    selection: &mut ChartSelection,
) -> bool {
    if !response.has_focus() || response.gained_focus() {
        return false;
    }
    // These keys act here; elsewhere egui moves the focus with them.
    let filter = EventFilter {
        horizontal_arrows: true,
        vertical_arrows: true,
        ..EventFilter::default()
    };
    ui.memory_mut(|memory| memory.set_focus_lock_filter(response.id, filter));
    let total = window.total();
    let mut changed = false;
    let keys: Vec<(Key, Modifiers)> = ui.input(|input| {
        let keys = input.events.iter().filter_map(|event| match event {
            Event::Key {
                key,
                pressed: true,
                modifiers,
                ..
            } => Some((*key, *modifiers)),
            _ => None,
        });
        keys.collect()
    });
    for (key, modifiers) in keys {
        let shift = modifiers.shift && !modifiers.ctrl && !modifiers.alt;
        if !(modifiers.is_none() || shift) {
            continue;
        }
        let about = selection.cursor().unwrap_or(window.range().start);
        match (key, shift) {
            (Key::ArrowRight, false) => selection.step(1, total),
            (Key::ArrowLeft, false) => selection.step(-1, total),
            (Key::ArrowRight, true) => selection.extend(1, total),
            (Key::ArrowLeft, true) => selection.extend(-1, total),
            (Key::Home, false) => selection.select(0, total),
            (Key::End, false) => selection.select(usize::MAX, total),
            (Key::Home, true) => selection.extend_to(0, total),
            (Key::End, true) => selection.extend_to(usize::MAX, total),
            (Key::PageDown | Key::PageUp, false) => {
                let len = isize::try_from(window.range().len()).unwrap_or(isize::MAX);
                window.pan(if key == Key::PageDown { len } else { -len });
                changed = true;
                continue;
            }
            (Key::Plus | Key::Equals, _) => {
                window.zoom_in(about);
                changed = true;
                continue;
            }
            (Key::Minus, false) => {
                window.zoom_out(about);
                changed = true;
                continue;
            }
            (Key::Num0, false) => {
                *window = ChartWindow::whole(total);
                changed = true;
                continue;
            }
            _ => continue,
        }
        if let Some(cursor) = selection.cursor() {
            window.show(cursor);
        }
        changed = true;
    }
    changed
}

/// Reads the pointer over a plot: a click chooses the bucket under it and
/// takes the keyboard, a drag stretches from it. Returns the bucket under
/// the pointer and whether the selection changed.
pub(super) fn read_pointer(
    response: &Response,
    bucket_at: &dyn Fn(f32) -> Option<usize>,
    selection: &mut ChartSelection,
    window: &ChartWindow,
) -> (Option<usize>, bool) {
    let total = window.total();
    let under = response.hover_pos().and_then(|at| bucket_at(at.x));
    let mut changed = false;
    if let Some(at) = response
        .interact_pointer_pos()
        .and_then(|at| bucket_at(at.x))
    {
        if response.drag_started() || response.clicked() {
            selection.select(at, total);
            response.request_focus();
            changed = true;
        } else if response.dragged() && selection.cursor() != Some(at) {
            selection.extend_to(at, total);
            changed = true;
        }
    }
    (under, changed)
}
