//! What the lines in view show besides their text: bookmarks, highlights and
//! search matches.

use std::collections::BTreeSet;
use std::ops::Range;

use logsy_model::ByteOffset;
use logsy_workspace::HighlightStyle;

use super::row_painter::RowMatches;
use crate::{ActiveSearch, Highlights, OpenView, Row, RowSlot, Selection};

/// The lines of `window` that have a bookmark. They are found by their place,
/// because a number can be unknown.
pub(super) fn bookmarked_lines(
    view: &OpenView<'_>,
    window: &[RowSlot<'_>],
) -> BTreeSet<ByteOffset> {
    let starts: BTreeSet<ByteOffset> = window
        .iter()
        .filter_map(|slot| match slot {
            RowSlot::Read { row, .. } => Some(row.start()),
            RowSlot::Waiting => None,
        })
        .collect();
    let (source, generation) = (view.source.id(), view.rows.generation());
    view.bookmarks
        .iter()
        .filter(|one| !one.stale && !one.unverified)
        .map(|one| one.bookmark)
        .filter(|at| (at.source, at.generation) == (source, generation))
        .map(|at| at.offset)
        .filter(|offset| starts.contains(offset))
        .collect()
}

/// The parts of `row` that highlight rules mark, with their style.
pub(super) fn highlights_in(
    highlights: Option<&Highlights>,
    row: &Row,
) -> Vec<(HighlightStyle, Range<usize>)> {
    let Some(highlights) = highlights else {
        return Vec::new();
    };
    let marks = highlights.marks_in(row).iter();
    marks
        .filter_map(|(rule, range)| Some((highlights.style_of(*rule)?, range.clone())))
        .collect()
}

/// What to mark in `row`.
pub(super) fn matches_in<'a>(
    search: Option<&'a ActiveSearch>,
    row: &Row,
    selection: Option<Selection>,
) -> RowMatches<'a> {
    let Some(search) = search else {
        return RowMatches::default();
    };
    let current = search
        .current()
        .filter(|found| found.line.start() == row.start());
    let is_selected = current.is_some_and(|found| {
        let matched = (found.matched.start(), found.matched.end());
        selection.is_some_and(|one| (one.start(), one.end()) == matched)
    });
    RowMatches {
        marks: search.marks_in(row),
        current: current.and_then(|found| {
            let start = row.text_offset(found.matched.start())?;
            let end = row.text_offset(found.matched.end());
            Some(start..end.unwrap_or(row.text().len()))
        }),
        is_selected,
    }
}
