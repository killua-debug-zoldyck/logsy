use std::fs;

use logsy_app::{OffsetTarget, go_to_offset};
use logsy_index::IndexError;
use logsy_model::{ByteOffset, FileGeneration};

use crate::support::{Opened, must, position, scanner, utf16};

fn at(line: u64, start: u64, character: u64) -> OffsetTarget {
    OffsetTarget::At {
        line: position(line, start),
        character: ByteOffset::new(character),
    }
}

#[test]
fn an_offset_inside_a_line_gives_the_line_and_the_character() {
    let log = Opened::new(b"one\r\ntwo\nthree");
    assert_eq!(log.offset(0), at(1, 0, 0));
    assert_eq!(log.offset(6), at(2, 5, 6));
    assert_eq!(log.offset(13), at(3, 9, 13));
}

#[test]
fn a_terminator_belongs_to_the_line_it_ends() {
    let log = Opened::new(b"one\r\ntwo\n");
    assert_eq!(log.offset(3), at(1, 0, 3));
    assert_eq!(log.offset(4), at(1, 0, 4));
    assert_eq!(log.offset(8), at(2, 5, 8));
}

#[test]
fn an_offset_inside_a_character_moves_to_its_first_byte() {
    // Line 2 is €x: the sign's three bytes are 2, 3 and 4.
    let log = Opened::new("a\n€x\n".as_bytes());
    for offset in 2..5 {
        assert_eq!(log.offset(offset), at(2, 2, 2), "offset {offset}");
    }
    assert_eq!(log.offset(5), at(2, 2, 5));
}

#[test]
fn an_offset_inside_a_utf16_code_unit_moves_to_the_unit() {
    let log = Opened::new(&utf16("a\n😀\n"));
    // Bytes: mark 0-1, a 2-3, LF 4-5, the pair 6-9, LF 10-11.
    assert_eq!(log.offset(3), at(1, 2, 2));
    assert_eq!(log.offset(5), at(1, 2, 4));
    for offset in 6..10 {
        assert_eq!(log.offset(offset), at(2, 6, 6), "offset {offset}");
    }
    assert_eq!(log.offset(11), at(2, 6, 10));
}

#[test]
fn an_offset_in_the_byte_order_mark_is_the_start_of_line_one() {
    let log = Opened::new(b"\xEF\xBB\xBFone\n");
    for offset in 0..4 {
        assert_eq!(log.offset(offset), at(1, 3, 3), "offset {offset}");
    }
}

#[test]
fn the_length_and_anything_after_it_are_past_the_end() {
    let log = Opened::new(b"one\n");
    assert_eq!(log.offset(4), OffsetTarget::PastEnd { len: 4 });
    assert_eq!(log.offset(u64::MAX), OffsetTarget::PastEnd { len: 4 });
}

#[test]
fn an_empty_file_has_no_offset() {
    assert_eq!(Opened::new(b"").offset(0), OffsetTarget::PastEnd { len: 0 });
    // A byte order mark alone is not a line either.
    let only_a_mark = Opened::new(b"\xEF\xBB\xBF");
    assert_eq!(only_a_mark.offset(1), OffsetTarget::PastEnd { len: 3 });
}

#[test]
fn an_offset_beyond_the_index_has_a_character_but_no_line_number() {
    let log = Opened::indexed("one\ntw€\nthree\n".as_bytes(), 5);
    assert_eq!(log.offset(4), at(2, 4, 4));
    assert_eq!(
        log.offset(8),
        OffsetTarget::Pending {
            character: ByteOffset::new(6),
            indexed_bytes: 5
        }
    );
}

#[test]
fn a_file_shorter_than_its_index_is_reported_as_changed() {
    let log = Opened::new(b"one\ntwo\nthree\n");
    must(fs::write(&log.path, b"one\n"));
    let result = go_to_offset(&log.source(), &mut scanner(), ByteOffset::new(6));
    assert!(
        matches!(result, Err(IndexError::SourceChanged { .. })),
        "{result:?}"
    );
}

#[test]
fn an_offset_of_an_older_generation_is_stale() {
    let log = Opened::new(b"one\n");
    let mut source = log.source();
    source.generation = FileGeneration::FIRST;
    let result = go_to_offset(&source, &mut scanner(), ByteOffset::new(0));
    assert!(
        matches!(result, Err(IndexError::StaleGeneration { .. })),
        "{result:?}"
    );
}
