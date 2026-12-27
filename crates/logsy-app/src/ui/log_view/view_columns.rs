//! Which columns of the lines in view are shown, while lines do not wrap.

use super::select_mouse::shown_selection;
use crate::{ActiveSearch, DisplayText, OpenView, RowSlot};

/// The column of the selection's active end, if its line is in `window`.
pub(super) fn caret_column(view: &OpenView<'_>, window: &[RowSlot<'_>]) -> Option<usize> {
    let active = shown_selection(view)?.active();
    let row = view.rows.row_with(active)?;
    let is_shown = window.iter().any(|slot| match slot {
        RowSlot::Read { row: shown, .. } => shown.start() == row.start(),
        RowSlot::Waiting => false,
    });
    let at = row.text_offset(active).unwrap_or(row.text().len());
    is_shown.then(|| DisplayText::columns(row.text().get(..at).unwrap_or_default()))
}

/// The first and the last column of the current match, if it still has to come
/// into view and its line is there.
pub(super) fn columns_to_reveal(
    search: &ActiveSearch,
    window: &[RowSlot<'_>],
) -> Option<(usize, usize)> {
    let current = search.current().filter(|_| search.reveals())?;
    window.iter().find_map(|slot| match slot {
        RowSlot::Read { row, .. } if row.start() == current.line.start() => {
            let len = row.text().len();
            let column = |offset| {
                let at = row.text_offset(offset).unwrap_or(len);
                DisplayText::columns(row.text().get(..at).unwrap_or_default())
            };
            Some((
                column(current.matched.start()),
                column(current.matched.end()),
            ))
        }
        _ => None,
    })
}

/// The first column to show so that those from `start` to `end` are in view,
/// or as many of them as fit, moved as little as needed.
pub(super) fn with_columns(first: usize, columns: usize, start: usize, end: usize) -> usize {
    let first = first.max((end + 2).saturating_sub(columns));
    first.min(start)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn columns_come_into_view_with_the_smallest_move() {
        for (first, start, end, expected) in [
            (0, 10, 20, 0),
            (0, 78, 81, 3),
            (50, 10, 20, 10),
            (50, 60, 70, 50),
            // Wider than the view: its start counts.
            (0, 100, 500, 100),
        ] {
            let moved = with_columns(first, 80, start, end);
            assert_eq!(moved, expected, "{first} {start}..{end}");
        }
    }
}
