use logsy_model::ByteOffset;

use crate::{DisplayText, Row, RowEnd, RowView};

/// How the keyboard moves the active end of a selection.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CaretMove {
    /// To the character before, in the line above if there is none.
    Left,
    /// To the character after, in the line below if there is none.
    Right,
    /// Down by so many lines, or up if negative, in the same column.
    Lines(i64),
    /// To the start of the line.
    LineStart,
    /// To the end of the line, as far as a view shows it.
    LineEnd,
    /// To the start of the source.
    Start,
    /// To the end of the source as it is now.
    End,
}

/// Where the active end at `from` is after `caret_move`, as far as `rows` has
/// the lines: at the edge of what it has read, it stays there. `None` if it has
/// not read the line of `from`.
///
/// The end of a source with a terminator at its end is a place of its own,
/// below the last line.
pub fn moved_caret(rows: &RowView, from: ByteOffset, caret_move: CaretMove) -> Option<ByteOffset> {
    match caret_move {
        CaretMove::Start => return Some(rows.content_start()),
        CaretMove::End => return Some(rows.source_end()),
        _ => {}
    }
    let Some(row) = rows.row_with(from) else {
        // Below the last line, if at all.
        let last = rows.row_before_offset(from)?;
        return Some(match caret_move {
            CaretMove::Left => end_of_text(last),
            CaretMove::Lines(count) if count < 0 => {
                let up = moved_caret(rows, last.start(), CaretMove::Lines(count + 1))?;
                rows.row_with(up)?.start()
            }
            _ => from,
        });
    };
    let at = row.text_offset(from).unwrap_or(row.text().len());
    Some(match caret_move {
        CaretMove::Left => match row.text().get(..at)?.chars().next_back() {
            Some(character) => row.source_offset(at - character.len_utf8())?,
            None => rows
                .row_before_offset(row.start())
                .map_or(from, end_of_text),
        },
        CaretMove::Right => match row.text().get(at..)?.chars().next() {
            Some(character) => row.source_offset(at + character.len_utf8())?,
            None => next_line(row).unwrap_or(from),
        },
        CaretMove::LineStart => row.start(),
        CaretMove::LineEnd => end_of_text(row),
        CaretMove::Lines(count) => {
            let column = DisplayText::columns(row.text().get(..at)?);
            lines_away(rows, row, count, column, from)
        }
        CaretMove::Start | CaretMove::End => from,
    })
}

fn lines_away(
    rows: &RowView,
    row: &Row,
    count: i64,
    column: usize,
    from: ByteOffset,
) -> ByteOffset {
    let mut row = row;
    for _ in 0..count.unsigned_abs() {
        let next = if count < 0 {
            rows.row_before_offset(row.start())
        } else {
            next_line(row).and_then(|next| rows.row(next))
        };
        row = match next {
            Some(next) => next,
            None if count < 0 && row.start() <= rows.content_start() => return row.start(),
            // Below the last line.
            None if count > 0 && is_last(rows, row) => return rows.source_end(),
            // Not read yet.
            None => break,
        };
    }
    if count == 0 {
        return from;
    }
    let display = DisplayText::new(row.text(), column, 1);
    let at = display
        .runs()
        .first()
        .map_or(row.text().len(), |run| run.source.start);
    row.source_offset(at).unwrap_or(row.start())
}

fn is_last(rows: &RowView, row: &Row) -> bool {
    match row.end() {
        RowEnd::NextLine(end) | RowEnd::EndOfSource(end) => end >= rows.source_end(),
        RowEnd::Unknown => false,
    }
}

fn next_line(row: &Row) -> Option<ByteOffset> {
    match row.end() {
        RowEnd::NextLine(next) => Some(next),
        RowEnd::EndOfSource(_) | RowEnd::Unknown => None,
    }
}

/// After the last character that a view shows of the line.
fn end_of_text(row: &Row) -> ByteOffset {
    row.source_offset(row.text().len()).unwrap_or(row.start())
}
