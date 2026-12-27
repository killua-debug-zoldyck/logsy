//! Going to a line or a byte offset of an indexed source.

mod go_to;
mod indexed_source;
mod line_position;

pub use go_to::{LineTarget, OffsetTarget, go_to_line, go_to_offset};
pub use indexed_source::IndexedSource;
pub use line_position::LinePosition;
