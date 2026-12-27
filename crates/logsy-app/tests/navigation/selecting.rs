use logsy_app::{Selection, SelectionError, select_lines};
use logsy_model::{ByteOffset, FileGeneration};

use crate::support::{GENERATION, Opened, SOURCE, must, scanner};

fn offset(raw: u64) -> ByteOffset {
    ByteOffset::new(raw)
}

fn bounds(selection: &Selection) -> (u64, u64) {
    (selection.start().get(), selection.end().get())
}

/// The whole lines from `from` to `to`, as anchor and active offsets.
fn lines(log: &Opened, from: u64, to: u64) -> (u64, u64) {
    let selected = select_lines(&log.source(), &mut scanner(), &log.at(from), &log.at(to));
    let selection = must(must(selected).ok_or("cancelled"));
    (selection.anchor().get(), selection.active().get())
}

#[test]
fn a_selection_covers_the_same_bytes_in_both_directions() {
    let forward = Selection::new(SOURCE, GENERATION, offset(3), offset(9));
    let backward = Selection::new(SOURCE, GENERATION, offset(9), offset(3));
    assert_eq!(bounds(&forward), (3, 9));
    assert_eq!(bounds(&backward), (3, 9));
    assert_ne!(forward, backward);
    assert_eq!(backward.anchor(), offset(9));
    assert_eq!(backward.active(), offset(3));
}

#[test]
fn extending_moves_the_active_end_past_the_anchor() {
    let mut selection = Selection::new(SOURCE, GENERATION, offset(5), offset(5));
    assert!(selection.is_empty());
    must(selection.extend_to(GENERATION, offset(8)));
    assert_eq!(bounds(&selection), (5, 8));
    must(selection.extend_to(GENERATION, offset(1)));
    assert_eq!(bounds(&selection), (1, 5));
    assert_eq!(selection.anchor(), offset(5));
    assert!(!selection.is_empty());
}

#[test]
fn extending_into_another_generation_is_refused_and_changes_nothing() {
    let mut selection = Selection::new(SOURCE, GENERATION, offset(5), offset(8));
    let before = selection;
    let later = FileGeneration::from_raw(4);
    let refused = selection.extend_to(later, offset(1));
    assert!(
        matches!(
            refused,
            Err(SelectionError::StaleGeneration { given, current })
                if given == GENERATION && current == later
        ),
        "{refused:?}"
    );
    assert_eq!(selection, before);
}

#[test]
fn whole_lines_include_their_terminators() {
    let log = Opened::new(b"one\r\ntwo\nthree\nfour");
    assert_eq!(lines(&log, 1, 1), (0, 5));
    assert_eq!(lines(&log, 1, 2), (0, 9));
    assert_eq!(lines(&log, 2, 3), (5, 15));
    // The last line has no terminator.
    assert_eq!(lines(&log, 3, 4), (9, 19));
}

#[test]
fn whole_lines_upwards_keep_the_anchor_line_selected() {
    let log = Opened::new(b"one\r\ntwo\nthree\nfour");
    assert_eq!(lines(&log, 3, 1), (15, 0));
    assert_eq!(lines(&log, 4, 2), (19, 5));
}

#[test]
fn whole_lines_of_another_generation_are_refused() {
    let log = Opened::new(b"one\ntwo\n");
    let mut stale = log.at(1);
    stale.generation = FileGeneration::FIRST;
    for (from, to) in [(stale, log.at(2)), (log.at(2), stale)] {
        let refused = select_lines(&log.source(), &mut scanner(), &from, &to);
        assert!(refused.is_err(), "{refused:?}");
    }
}

#[test]
fn selecting_all_leaves_out_the_byte_order_mark() {
    let log = Opened::indexed(b"\xEF\xBB\xBFone\ntwo", 4);
    let len = must(log.reader.current_len());
    let all = Selection::all(SOURCE, GENERATION, log.encoding, len);
    // It needs no index: the index has seen only 4 bytes.
    assert_eq!((all.anchor().get(), all.active().get()), (3, 10));
}

#[test]
fn selecting_all_of_an_empty_file_selects_nothing() {
    let log = Opened::new(b"\xEF\xBB\xBF");
    assert!(Selection::all(SOURCE, GENERATION, log.encoding, 3).is_empty());
    // Shorter than its own mark: truncated since it was detected.
    assert!(Selection::all(SOURCE, GENERATION, log.encoding, 1).is_empty());
}
