use eframe::egui::accesskit::{Orientation, Role};
use eframe::egui::{Id, Rect, Sense, Ui, pos2};

use super::{Palette, sizes};

/// The direction that a scroll bar scrolls.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) enum Axis {
    Vertical,
    Horizontal,
}

/// The shortest way in pixels that counts as moving the handle.
const SMALLEST_MOVE: f64 = 0.01;

/// What is remembered while the bar is held.
#[derive(Clone, Copy)]
struct Held {
    /// Where the handle was taken, from its start.
    grip: f32,
    /// The fraction that was asked for last.
    asked: f64,
}

/// A scroll bar that works with fractions in 64-bit floats. The place in the
/// file comes from the view; this only turns pixels into a fraction of it.
pub(super) struct ScrollBar<'a> {
    pub(super) id: Id,
    /// What it moves through, for screen readers.
    pub(super) name: &'a str,
    pub(super) axis: Axis,
    pub(super) track: Rect,
    /// Where the view is: 0 at the start, 1 at the end.
    pub(super) fraction: f64,
    /// How much of everything the view shows, for the length of the handle.
    pub(super) shown: f64,
}

impl ScrollBar<'_> {
    /// Draws it, and returns where the user moves it. While it is held still it
    /// asks for nothing: the view stops at the start of a line, so it is seldom
    /// exactly at the fraction that was asked for.
    pub(super) fn draw(&self, ui: &Ui, palette: &Palette) -> Option<f64> {
        let id = self.id;
        // Tab does not stop here: the keys of the view do the same.
        let response = ui.interact(self.track, id, Sense::CLICK | Sense::DRAG);
        let is_vertical = self.axis == Axis::Vertical;
        self.speak(ui, is_vertical);
        let (start, length) = match self.axis {
            Axis::Vertical => (self.track.min.y, self.track.height()),
            Axis::Horizontal => (self.track.min.x, self.track.width()),
        };
        let shortest = sizes::SCROLL_HANDLE_MIN.min(length);
        let handle = (length * self.shown.clamp(0.0, 1.0) as f32).clamp(shortest, length);
        let room = f64::from(length - handle);
        let painter = ui.painter();
        painter.rect_filled(self.track, 0.0, palette.sidebar);
        if room <= 0.0 {
            return None;
        }

        let at = start + (self.fraction.clamp(0.0, 1.0) * room) as f32;
        let pointer = response.interact_pointer_pos().map(|pos| match self.axis {
            Axis::Vertical => pos.y,
            Axis::Horizontal => pos.x,
        });
        let mut moved = None;
        let mut is_news = false;
        if let Some(pointer) = pointer.filter(|_| response.is_pointer_button_down_on()) {
            // The handle is held where it was taken; a press beside it takes
            // its middle.
            let is_new = ui.input(|input| input.pointer.primary_pressed());
            let held = ui.data_mut(|data| {
                if is_new {
                    let inside = pointer - at;
                    let grip = if (0.0..=handle).contains(&inside) {
                        inside
                    } else {
                        handle / 2.0
                    };
                    data.insert_temp(
                        id,
                        Held {
                            grip,
                            asked: self.fraction,
                        },
                    );
                }
                let start = Held {
                    grip: handle / 2.0,
                    asked: self.fraction,
                };
                data.get_temp(id).unwrap_or(start)
            });
            let place = f64::from(pointer - held.grip - start);
            let fraction = (place / room).clamp(0.0, 1.0);
            // A press on the handle asks for the place where it is, give or
            // take the pixels that a 32-bit float can tell apart.
            is_news = (fraction - held.asked).abs() * room > SMALLEST_MOVE;
            if is_news {
                let grip = held.grip;
                let held = Held {
                    grip,
                    asked: fraction,
                };
                ui.data_mut(|data| data.insert_temp(id, held));
            }
            moved = Some(fraction);
        }
        // While it is held it stays below the pointer, also when the rows of
        // the new place are still being read.
        let at = moved.map_or(at, |fraction| start + (fraction * room) as f32);
        let inset = sizes::SPACE / 2.0;
        let handle = match self.axis {
            Axis::Vertical => Rect::from_min_max(
                pos2(self.track.min.x + inset, at),
                pos2(self.track.max.x - inset, at + handle),
            ),
            Axis::Horizontal => Rect::from_min_max(
                pos2(at, self.track.min.y + inset),
                pos2(at + handle, self.track.max.y - inset),
            ),
        };
        let color = if moved.is_some() {
            palette.accent
        } else if response.hovered() {
            palette.secondary_text
        } else {
            palette.muted_text
        };
        painter.rect_filled(handle, sizes::CORNER_RADIUS, color);
        moved.filter(|_| is_news)
    }

    /// Tells screen readers where it is, in percent.
    fn speak(&self, ui: &Ui, is_vertical: bool) {
        ui.ctx().accesskit_node_builder(self.id, |node| {
            node.set_role(Role::ScrollBar);
            node.set_label(self.name);
            node.set_orientation(if is_vertical {
                Orientation::Vertical
            } else {
                Orientation::Horizontal
            });
            node.set_min_numeric_value(0.0);
            node.set_max_numeric_value(100.0);
            node.set_numeric_value((self.fraction.clamp(0.0, 1.0) * 100.0).round());
        });
    }
}
