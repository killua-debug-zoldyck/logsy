use eframe::egui::{MouseWheelUnit, Vec2};

/// Rows for one notch of the wheel, as Windows sets it by default.
pub(super) const ROWS_PER_NOTCH: f32 = 3.0;
/// Pixels that a touchpad moves for one row.
const PIXELS_PER_ROW: f32 = 20.0;

/// How many notches a wheel turned, or a touchpad moved. `None` if the system
/// counts in pages.
pub(super) fn notches(unit: MouseWheelUnit, delta: Vec2) -> Option<Vec2> {
    match unit {
        MouseWheelUnit::Line => Some(delta),
        MouseWheelUnit::Point => Some(delta / (PIXELS_PER_ROW * ROWS_PER_NOTCH)),
        MouseWheelUnit::Page => None,
    }
}
