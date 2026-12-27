use logsy_io::ByteDigest;
use logsy_model::{ByteOffset, ByteSpan, FileGeneration, LineRange};
use rusqlite::{Transaction, params};

use super::cells::{Cells, ReadFailure};
use crate::{SavedBookmark, SavedMark, SavedPosition};

/// The stored kinds of a mark. Stored names never change.
const LINE: &str = "line";
const EVENT: &str = "event";

/// Writes `bookmark` as row `id`. Its numbers were checked to fit SQLite's
/// signed integers.
pub(super) fn save_bookmark(
    transaction: &Transaction<'_>,
    id: i64,
    bookmark: &SavedBookmark,
) -> rusqlite::Result<()> {
    let (kind, generation, first_line, start) = match bookmark.mark {
        SavedMark::Line(position) => (
            LINE,
            position.generation,
            position.line,
            position.offset.get(),
        ),
        SavedMark::Event {
            generation,
            span,
            lines,
        } => (EVENT, generation, lines.first(), span.start().get()),
    };
    let (line_count, end) = match bookmark.mark {
        SavedMark::Line(_) => (None, None),
        SavedMark::Event { span, lines, .. } => (Some(lines.count()), Some(span.end().get())),
    };
    transaction
        .execute(
            "INSERT INTO bookmarks (id, source, kind, generation, first_line, line_count,
                                    span_start, span_end, digest_end, digest, rewritten,
                                    annotation)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
            params![
                id,
                bookmark.source as i64,
                kind,
                generation.get(),
                first_line.cast_signed(),
                line_count.map(u64::cast_signed),
                start.cast_signed(),
                end.map(u64::cast_signed),
                bookmark
                    .digest
                    .map(|digest| digest.span.end().get().cast_signed()),
                // All 64 bits are used; they are kept.
                bookmark.digest.map(|digest| digest.value.cast_signed()),
                bookmark.rewritten,
                bookmark.annotation,
            ],
        )
        .map(|_| ())
}

/// Reads the bookmark at `place`.
pub(super) fn read_bookmark(
    cells: &Cells<'_, '_>,
    place: usize,
) -> Result<SavedBookmark, ReadFailure> {
    if usize::try_from(cells.value::<i64>("id")?) != Ok(place) {
        return Err(cells.problem("id", "bookmarks are numbered from 0 without gaps"));
    }
    let start = ByteOffset::new(cells.number("span_start")?);
    Ok(SavedBookmark {
        source: cells.number("source")?,
        mark: read_mark(cells, start)?,
        digest: read_digest(cells, start)?,
        rewritten: cells.flag("rewritten")?,
        annotation: cells.value("annotation")?,
    })
}

fn read_mark(cells: &Cells<'_, '_>, start: ByteOffset) -> Result<SavedMark, ReadFailure> {
    let generation = FileGeneration::from_raw(cells.number("generation")?);
    let first = cells.number("first_line")?;
    let count = cells.optional_number("line_count")?;
    let end = cells.optional_offset("span_end")?;
    let kind: String = cells.value("kind")?;
    match (kind.as_str(), count, end) {
        (LINE, None, None) => Ok(SavedMark::Line(SavedPosition {
            generation,
            line: first,
            offset: start,
        })),
        (EVENT, Some(count), Some(end)) => Ok(SavedMark::Event {
            generation,
            span: ByteSpan::new(start, end)
                .map_err(|_| cells.problem("span_end", "it is before the start"))?,
            lines: LineRange::new(first, count)
                .map_err(|_| cells.problem("line_count", "there are no such lines"))?,
        }),
        (LINE | EVENT, ..) => Err(cells.problem("kind", "it does not fit the rest of the row")),
        _ => Err(cells.problem("kind", "it is not a kind that Logsy writes")),
    }
}

fn read_digest(
    cells: &Cells<'_, '_>,
    start: ByteOffset,
) -> Result<Option<ByteDigest>, ReadFailure> {
    let value: Option<i64> = cells.value("digest")?;
    match (cells.optional_offset("digest_end")?, value) {
        (None, None) => Ok(None),
        (Some(end), Some(value)) => Ok(Some(ByteDigest {
            span: ByteSpan::new(start, end)
                .map_err(|_| cells.problem("digest_end", "it is before the start"))?,
            value: value.cast_unsigned(),
        })),
        _ => Err(cells.problem("digest", "half of it is missing")),
    }
}
