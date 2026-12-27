//! The newest line of an index, for views that follow a growing source.

use logsy_index::LineIndex;
use logsy_io::{EncodingChoice, resolve_encoding};
use logsy_model::ByteOffset;

use crate::support::{interval, must, utf8};

/// The newest line after each piece was appended.
fn newest(index: &mut LineIndex, pieces: &[&[u8]]) -> Vec<Option<(u64, u64)>> {
    let newest = |index: &LineIndex| index.last_line().map(|(line, at)| (line, at.get()));
    let mut seen = vec![newest(index)];
    for piece in pieces {
        must(index.append(piece), "append");
        seen.push(newest(index));
    }
    seen
}

#[test]
fn a_partial_line_is_the_newest_until_the_next_one_begins() {
    let mut index = LineIndex::new(interval(2), utf8());
    let seen = newest(
        &mut index,
        &[b"on", b"e\n", b"two\nthree\n", b"\n", b"five"],
    );
    let expected = [
        None,
        Some((1, 0)),
        // Its terminator completes line 1; it does not start line 2.
        Some((1, 0)),
        Some((3, 8)),
        Some((4, 14)),
        Some((5, 15)),
    ];
    assert_eq!(seen, expected);
}

#[test]
fn a_byte_order_mark_is_not_a_line() {
    let encoding = resolve_encoding(EncodingChoice::Detect, b"\xFF\xFE");
    let mut index = LineIndex::new(interval(2), encoding);
    // The line feed arrives in two halves.
    let seen = newest(&mut index, &[b"\xFF\xFE", b"a\0\n", b"\0", b"b\0"]);
    assert_eq!(seen, [None, None, Some((1, 2)), Some((1, 2)), Some((2, 6))]);
    assert_eq!(index.last_line(), Some((2, ByteOffset::new(6))));
}
