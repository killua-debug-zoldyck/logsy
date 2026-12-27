//! The record that a bookmark stands for: a bookmarked event as it is, a
//! bookmarked line as a record of that one line.

use logsy_index::{FollowedIndex, IndexError, LineLookup, LineScanner};
use logsy_io::PositionedReader;
use logsy_model::{EventRef, LineRange, Provenance};

use crate::Marked;

/// The record of `marked`, whose source has `index` and `reader`.
///
/// A line is found again in the index, as a span without its terminator,
/// as an event's is. Lines can be long, so call it in a task.
///
/// # Errors
///
/// Says why, if the index is of another generation now, no longer has the
/// line, has another line there, or reading it fails.
pub(super) fn event_of(
    marked: Marked,
    index: &FollowedIndex,
    reader: &PositionedReader,
    scanner: &mut LineScanner,
) -> Result<EventRef, String> {
    let line = match marked {
        Marked::Event(event) => return Ok(event),
        Marked::Line(line) => line,
    };
    let refused = |why: &str| format!("bookmarked line {}: {why}", line.line);
    let found = index
        .index(line.generation)
        .and_then(|index| LineLookup::new(index, reader).line_span(scanner, line.line));
    let span = match found {
        Ok(Some(span)) if span.start() == line.offset => span,
        Ok(_) => return Err(refused("the file no longer has it where it was bookmarked")),
        Err(IndexError::StaleGeneration { .. }) => {
            return Err(refused("the file was rotated or truncated since"));
        }
        Err(error) => return Err(refused(&error.to_string())),
    };
    let lines = LineRange::new(line.line, 1).map_err(|error| refused(&error.to_string()))?;
    let provenance = Provenance::new(line.source, line.generation, span);
    Ok(EventRef::new(provenance, lines))
}
