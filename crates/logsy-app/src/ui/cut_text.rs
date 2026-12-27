//! One line of text in a row of a list, cut with a sign if it does not fit.

use eframe::egui::text::{LayoutJob, TextWrapping};
use eframe::egui::{Align2, Color32, Painter, Pos2};

/// Draws `job` from `at`, the middle of its left edge, no wider than `width`.
/// `color` is for the sign and whatever has no colour of its own.
pub(super) fn draw_cut(
    painter: &Painter,
    at: Pos2,
    mut job: LayoutJob,
    width: f32,
    color: Color32,
) {
    job.wrap = TextWrapping::truncate_at_width(width.max(1.0));
    let galley = painter.layout_job(job);
    let place = Align2::LEFT_CENTER.anchor_size(at, galley.size());
    painter.galley(place.min, galley, color);
}
