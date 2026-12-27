use logsy_app::RowEnd;
use logsy_model::ByteOffset;

use crate::support::{Viewer, lines};

#[test]
fn it_opens_at_the_start_with_numbers_before_anything_is_indexed() {
    let mut viewer = Viewer::new(&lines(100));
    assert_eq!(viewer.shown(), ["..."; 10], "nothing is read yet");
    viewer.settle();
    let expected: Vec<_> = (1..=10).map(|n| format!("{n} line {n}")).collect();
    assert_eq!(viewer.shown(), expected);
}

#[test]
fn a_source_shorter_than_the_window_shows_what_it_has() {
    let mut viewer = Viewer::new(b"one\n\nthree");
    viewer.settle();
    assert_eq!(viewer.shown(), ["1 one", "2 ", "3 three"]);
    viewer.view.scroll_rows(5);
    viewer.settle();
    assert_eq!(viewer.shown().len(), 3, "there is nothing to scroll to");
}

#[test]
fn an_empty_source_has_no_rows_and_asks_for_none() {
    for contents in [&b""[..], b"\xEF\xBB\xBF"] {
        let mut viewer = Viewer::new(contents);
        viewer.view.to_end();
        viewer.settle();
        assert!(viewer.shown().is_empty());
        assert_eq!(viewer.view.fraction(), 0.0);
    }
}

#[test]
fn terminators_and_byte_order_marks_are_not_text() {
    let mut viewer = Viewer::new(b"\xEF\xBB\xBFa\r\nb\r\r\n\r\nd\n");
    viewer.settle();
    assert_eq!(viewer.shown(), ["1 a", "2 b\r", "3 ", "4 d"]);
}

#[test]
fn utf_16_is_decoded_and_split_at_its_own_line_feeds() {
    for little in [true, false] {
        // U+0A0D and U+0D0A hold the bytes of CR and LF and are neither.
        let text = "\u{feff}ab\r\n\u{0a0d}\u{0d0a}x\n\u{1F600}";
        let bytes: Vec<u8> = text
            .encode_utf16()
            .flat_map(|unit| {
                if little {
                    unit.to_le_bytes()
                } else {
                    unit.to_be_bytes()
                }
            })
            .collect();
        let mut viewer = Viewer::new(&bytes);
        viewer.settle();
        assert_eq!(
            viewer.shown(),
            ["1 ab", "2 \u{0a0d}\u{0d0a}x", "3 \u{1F600}"]
        );
        viewer.view.to_end();
        viewer.settle();
        assert_eq!(viewer.shown().len(), 3);
    }
}

#[test]
fn a_row_maps_its_text_to_source_bytes_and_back() {
    let mut viewer = Viewer::new("ä\u{1F600}x\r\nnext".as_bytes());
    viewer.settle();
    let row = viewer.view.row(ByteOffset::new(0)).cloned();
    let Some(row) = row else {
        panic!("the first row is there");
    };
    assert_eq!(row.end(), RowEnd::NextLine(ByteOffset::new(9)));
    for (text, byte) in [(0, 0), (2, 2), (6, 6), (7, 7)] {
        assert_eq!(row.source_offset(text), Some(ByteOffset::new(byte)));
        assert_eq!(row.text_offset(ByteOffset::new(byte)), Some(text));
    }
    assert_eq!(row.source_offset(8), None, "the terminator is not text");
    assert_eq!(row.text_offset(ByteOffset::new(8)), Some(7), "at the end");
    assert_eq!(row.text_offset(ByteOffset::new(10)), None);
}

#[test]
fn how_much_is_read_depends_on_the_window_and_not_on_the_source() {
    let read = |count: usize| {
        let mut viewer = Viewer::indexed(&lines(count));
        viewer.settle();
        viewer.view.to_fraction(0.5);
        viewer.settle();
        viewer.view.to_end();
        viewer.settle();
        viewer.rows_read
    };
    let small = read(1_000);
    assert!(small <= 3 * 3 * 10, "{small}");
    assert_eq!(read(100_000), small);
}
