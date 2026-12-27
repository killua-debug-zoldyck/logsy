//! `RowView` given a place that a tampered investigation file could hold.

use logsy_io::{ResolvedEncoding, SourceEncoding};
use logsy_model::{ByteOffset, FileGeneration};

use super::{RowLimits, RowTop, RowView};

/// A UTF-8 file of 100 bytes whose text starts after a byte order mark.
fn with_bom() -> RowView {
    let encoding = ResolvedEncoding {
        encoding: SourceEncoding::Utf8,
        content_start: ByteOffset::new(3),
        has_bom: true,
    };
    RowView::new(
        FileGeneration::from_raw(1),
        encoding,
        100,
        RowLimits::default(),
    )
}

#[test]
fn a_known_line_before_the_text_is_the_start() {
    // A saved anchor is taken as it is when its file did not change; nothing
    // stops a hand-edited one from pointing into the byte order mark.
    let mut rows = with_bom();
    rows.jump_to_line(RowTop {
        offset: ByteOffset::new(0),
        line: Some(1),
    });
    assert_eq!(rows.top().offset, ByteOffset::new(3));
    assert_eq!(rows.fraction(), 0.0);
}
