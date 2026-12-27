use logsy_app::{LineTarget, go_to_line};
use logsy_index::IndexError;
use logsy_model::{ByteOffset, ByteSpan, EventRef, FileGeneration, LineRange, Provenance};

use crate::support::{GENERATION, Opened, SOURCE, must, position, scanner, utf16};

#[test]
fn every_line_is_found_at_its_first_byte() {
    let log = Opened::new(b"one\r\ntwo\n\nfour\nfive");
    assert_eq!(log.line(1), LineTarget::At(position(1, 0)));
    assert_eq!(log.line(2), LineTarget::At(position(2, 5)));
    assert_eq!(log.line(3), LineTarget::At(position(3, 9)));
    assert_eq!(log.line(4), LineTarget::At(position(4, 10)));
    assert_eq!(log.line(5), LineTarget::At(position(5, 15)));
}

#[test]
fn line_zero_is_its_own_answer() {
    assert_eq!(Opened::new(b"one\n").line(0), LineTarget::LineZero);
    assert_eq!(Opened::new(b"").line(0), LineTarget::LineZero);
}

#[test]
fn a_line_past_the_end_reports_the_last_line() {
    // The final terminator ends line 2; it does not start line 3.
    let log = Opened::new(b"one\ntwo\n");
    assert_eq!(log.line(3), LineTarget::PastEnd { last_line: 2 });
    assert_eq!(log.line(u64::MAX), LineTarget::PastEnd { last_line: 2 });
}

#[test]
fn an_empty_file_has_no_line_one() {
    assert_eq!(
        Opened::new(b"").line(1),
        LineTarget::PastEnd { last_line: 0 }
    );
    let only_a_mark = Opened::new(b"\xEF\xBB\xBF");
    assert_eq!(only_a_mark.line(1), LineTarget::PastEnd { last_line: 0 });
}

#[test]
fn a_line_beyond_the_index_is_pending_not_past_the_end() {
    let log = Opened::indexed(b"one\ntwo\nthree\n", 6);
    // Line 2 starts in the indexed bytes, although it ends after them.
    assert_eq!(log.line(2), LineTarget::At(position(2, 4)));
    let pending = LineTarget::Pending {
        indexed_lines: 2,
        indexed_bytes: 6,
    };
    assert_eq!(log.line(3), pending);
    assert_eq!(log.line(400), pending);
}

#[test]
fn utf16_lines_start_after_whole_code_units() {
    // U+0A0A holds two 0x0A bytes and ends no line.
    let log = Opened::new(&utf16("a\u{0A0A}\r\nb\n"));
    assert_eq!(log.line(1), LineTarget::At(position(1, 2)));
    assert_eq!(log.line(2), LineTarget::At(position(2, 10)));
    assert_eq!(log.line(3), LineTarget::PastEnd { last_line: 2 });
}

#[test]
fn an_event_leads_to_its_first_line() {
    let log = Opened::new(b"one\n2 boom\n  at a\nnext\n");
    let span = must(ByteSpan::new(ByteOffset::new(4), ByteOffset::new(17)));
    let event = EventRef::new(
        Provenance::new(SOURCE, GENERATION, span),
        must(LineRange::new(2, 2)),
    );
    assert_eq!(LineTarget::At(event.into()), log.line(2));
}

#[test]
fn a_request_about_an_older_generation_is_stale() {
    let log = Opened::new(b"one\ntwo\n");
    let mut source = log.source();
    source.generation = FileGeneration::from_raw(2);
    let result = go_to_line(&source, &mut scanner(), 1);
    assert!(
        matches!(
            result,
            Err(IndexError::StaleGeneration { requested, current })
                if requested.get() == 2 && current == GENERATION
        ),
        "{result:?}"
    );
}
