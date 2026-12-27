use eframe::egui::Painter;
use logsy_model::ByteOffset;

use super::row_layout::RowLayout;
use super::row_painter::RowLook;
use crate::{OpenView, Row, RowEnd, RowSlot};

/// The room that rows of wrapped lines have in this frame.
pub(super) struct Room {
    /// The height of the part of the view that rows are drawn in.
    pub(super) height: f32,
    /// The height of a row of one line, with the line spacing.
    pub(super) line_height: f32,
    /// The line spacing.
    pub(super) gap: f32,
    /// The most rows the window may have: as many lines of one row as fit.
    pub(super) most: usize,
}

/// How high each row of the window is when lines wrap: its laid out text and
/// the line spacing. A row that is being read is one line high. Only the rows
/// of the window are laid out.
pub(super) fn heights(
    painter: &Painter,
    look: &RowLook<'_>,
    window: &[RowSlot<'_>],
    room: &Room,
) -> Vec<f32> {
    let height = |slot: &RowSlot<'_>| match slot {
        RowSlot::Read { row, .. } => height_of(painter, look, row, room.gap),
        RowSlot::Waiting => room.line_height,
    };
    window.iter().map(height).collect()
}

fn height_of(painter: &Painter, look: &RowLook<'_>, row: &Row, gap: f32) -> f32 {
    let layout = RowLayout::new(painter, look, row, &[], &[]);
    (layout.galley.size().y + gap).ceil()
}

/// Makes the window hold exactly the lines that fit into `room`, so that
/// everything the window holds is in view: what scrolls, pages, follows the
/// end and brings a line into view keeps working by whole lines. At the end
/// of the source the last line stays at the bottom.
///
/// `capacity` is how many rows the window has room for now, and `heights`
/// those of the rows it shows. Returns the new capacity if it changed; the
/// window's rows are then taken again.
pub(super) fn fit_window(
    painter: &Painter,
    look: &RowLook<'_>,
    view: &mut OpenView<'_>,
    heights: &[f32],
    capacity: usize,
    room: &Room,
) -> Option<usize> {
    let at_end = view.rows.shows_end();
    let fitting = if at_end {
        fit(heights.iter().rev(), room.height)
    } else {
        fit(heights.iter(), room.height)
    };
    let shown = heights.len();
    if fitting < shown {
        view.rows.resize(fitting);
        if at_end {
            view.rows.to_end();
        }
        return Some(fitting);
    }
    // A window with fewer rows than room for them holds all there are.
    if shown < capacity || capacity >= room.most {
        return None;
    }
    let left = room.height - heights.iter().sum::<f32>();
    let next = if at_end {
        // The line above the window comes in.
        let top = view.rows.window().first().and_then(start_of)?;
        if top <= view.rows.content_start() {
            return None;
        }
        view.rows.row_before_offset(top)
    } else {
        let next = view.rows.window().last().and_then(next_start)?;
        view.rows.row(next)
    };
    let next = next.map(|row| height_of(painter, look, row, room.gap));
    // A row that is not read yet counts as one line; once read, a row that
    // does not fit goes again.
    if next.unwrap_or(room.line_height) > left {
        return None;
    }
    view.rows.resize(capacity + 1);
    Some(capacity + 1)
}

/// How many of `heights`, in order, fit into `room`: at least one, so that a
/// line higher than the view is still shown, from its top.
fn fit<'a>(heights: impl Iterator<Item = &'a f32>, room: f32) -> usize {
    let mut used = 0.0;
    let mut count = 0;
    for height in heights {
        used += height;
        if used > room {
            break;
        }
        count += 1;
    }
    count.max(1)
}

fn start_of(slot: &RowSlot<'_>) -> Option<ByteOffset> {
    match slot {
        RowSlot::Read { row, .. } => Some(row.start()),
        RowSlot::Waiting => None,
    }
}

/// Where the line after `slot` starts, if there is one.
fn next_start(slot: &RowSlot<'_>) -> Option<ByteOffset> {
    match slot {
        RowSlot::Read { row, .. } => match row.end() {
            RowEnd::NextLine(next) => Some(next),
            RowEnd::EndOfSource(_) | RowEnd::Unknown => None,
        },
        RowSlot::Waiting => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn as_many_rows_fit_as_there_is_room_for_and_at_least_one() {
        assert_eq!(fit([10.0, 20.0, 30.0].iter(), 60.0), 3);
        assert_eq!(fit([10.0, 20.0, 30.0].iter(), 59.0), 2);
        assert_eq!(fit([100.0, 20.0].iter(), 60.0), 1);
        assert_eq!(fit([].iter(), 60.0), 1);
    }
}
