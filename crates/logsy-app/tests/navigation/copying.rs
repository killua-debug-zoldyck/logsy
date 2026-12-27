use std::fs;

use logsy_app::{
    CopiedText, CopyLimit, CopyOutcome, DEFAULT_MAX_COPY_BYTES, MAX_COPY_BYTES_CEILING, Selection,
    SelectionError, copy_selection,
};
use logsy_io::{PositionedReader, ReadLimits};
use logsy_model::{ByteOffset, ByteSpan, CancellationToken, FileGeneration};

use crate::support::{GENERATION, Opened, SOURCE, must, utf16};

fn selection(from: u64, to: u64) -> Selection {
    Selection::new(
        SOURCE,
        GENERATION,
        ByteOffset::new(from),
        ByteOffset::new(to),
    )
}

fn span(start: u64, end: u64) -> ByteSpan {
    must(ByteSpan::new(ByteOffset::new(start), ByteOffset::new(end)))
}

fn limit(max: u64) -> CopyLimit {
    must(CopyLimit::new(max))
}

fn try_copy(log: &Opened, from: u64, to: u64, max: u64) -> Result<CopyOutcome, SelectionError> {
    copy_selection(
        &log.reader,
        log.encoding,
        GENERATION,
        &selection(from, to),
        limit(max),
        &CancellationToken::new(),
    )
}

fn copy(log: &Opened, from: u64, to: u64) -> CopiedText {
    match must(try_copy(log, from, to, 1024)) {
        CopyOutcome::Copied(copied) => copied,
        CopyOutcome::Cancelled => panic!("nothing cancelled it"),
    }
}

#[test]
fn the_text_is_copied_exactly_with_its_line_endings() {
    let log = Opened::new(b"one\r\ntwo\nthree");
    let copied = copy(&log, 1, 12);
    assert_eq!(copied.text, "ne\r\ntwo\nthr");
    assert_eq!(copied.replaced, 0);
    assert_eq!(copied.span, span(1, 12));
}

#[test]
fn every_script_and_a_character_that_no_font_has_are_copied_as_they_are() {
    // The window draws U+10FFFD as a box; the copy holds the character.
    let text = "Ошибка 错误 エラー 오류 त्रुटि 😀 \u{10FFFD}\n";
    let log = Opened::new(text.as_bytes());
    let copied = copy(&log, 0, text.len() as u64);
    assert_eq!(copied.text, text);
    assert_eq!(copied.replaced, 0);
}

#[test]
fn a_backward_selection_copies_the_same_text() {
    let log = Opened::new(b"one\ntwo\n");
    assert_eq!(copy(&log, 6, 1), copy(&log, 1, 6));
}

#[test]
fn an_empty_selection_copies_nothing() {
    let log = Opened::new(b"one\n");
    assert_eq!(copy(&log, 2, 2).text, "");
    assert_eq!(copy(&log, 4, 4).text, "");
}

#[test]
fn utf16_is_copied_as_text() {
    let log = Opened::new(&utf16("é😀\r\nb"));
    let copied = copy(&log, 0, 14);
    assert_eq!(copied.text, "é😀\r\nb");
    // The byte order mark is not text.
    assert_eq!(copied.span, span(2, 14));
}

#[test]
fn an_end_inside_a_character_stands_before_that_character() {
    let log = Opened::new("a€b".as_bytes());
    assert_eq!(copy(&log, 0, 2).text, "a");
    assert_eq!(copy(&log, 2, 5).text, "€b");
    assert_eq!(copy(&log, 2, 3).text, "");
    assert_eq!(copy(&log, 0, 2).replaced, 0);
}

#[test]
fn invalid_bytes_are_replaced_and_counted() {
    // Two invalid sequences, and one real U+FFFD, which is not counted.
    let log = Opened::new(b"a\xFFb\xE2\x82c\xEF\xBF\xBDd");
    let copied = copy(&log, 0, 10);
    assert_eq!(copied.text, "a\u{FFFD}b\u{FFFD}c\u{FFFD}d");
    assert_eq!(copied.replaced, 2);
}

#[test]
fn replacements_are_counted_over_every_read() {
    let log = Opened::new(&b"ab\xFFcd".repeat(20));
    let reader = must(PositionedReader::open(&log.path, must(ReadLimits::new(8))));
    let outcome = copy_selection(
        &reader,
        log.encoding,
        GENERATION,
        &selection(0, 100),
        limit(100),
        &CancellationToken::new(),
    );
    match must(outcome) {
        CopyOutcome::Copied(copied) => {
            assert_eq!(copied.text, "ab\u{FFFD}cd".repeat(20));
            assert_eq!(copied.replaced, 20);
        }
        CopyOutcome::Cancelled => panic!("nothing cancelled it"),
    }
}

#[test]
fn characters_split_between_reads_stay_whole() {
    let text = "a€b😀é\r\n".repeat(50);
    let log = Opened::new(text.as_bytes());
    for max_read in [4, 5, 7, 64] {
        let reader = must(PositionedReader::open(
            &log.path,
            must(ReadLimits::new(max_read)),
        ));
        let outcome = copy_selection(
            &reader,
            log.encoding,
            GENERATION,
            &selection(0, text.len() as u64),
            limit(10_000),
            &CancellationToken::new(),
        );
        match must(outcome) {
            CopyOutcome::Copied(copied) => {
                assert!(copied.text == text, "read limit {max_read}");
                assert_eq!(copied.replaced, 0);
            }
            CopyOutcome::Cancelled => panic!("nothing cancelled it"),
        }
    }
}

#[test]
fn a_read_limit_below_one_character_is_refused() {
    let log = Opened::new("😀😀".as_bytes());
    let reader = must(PositionedReader::open(&log.path, must(ReadLimits::new(3))));
    let refused = copy_selection(
        &reader,
        log.encoding,
        GENERATION,
        &selection(0, 8),
        limit(100),
        &CancellationToken::new(),
    );
    assert!(
        matches!(refused, Err(SelectionError::Read(_))),
        "{refused:?}"
    );
}

#[test]
fn a_selection_above_the_limit_is_refused_with_its_size() {
    let log = Opened::new(b"one\ntwo\n");
    assert!(try_copy(&log, 0, 8, 8).is_ok());
    let refused = try_copy(&log, 0, 8, 7);
    assert!(
        matches!(refused, Err(SelectionError::TooLarge { bytes: 8, max: 7 })),
        "{refused:?}"
    );
    let message = refused.expect_err("refused").to_string();
    assert!(message.contains('8') && message.contains('7'), "{message}");
}

#[test]
fn a_selection_of_another_generation_is_stale() {
    let log = Opened::new(b"one\ntwo\n");
    let current = FileGeneration::from_raw(4);
    let refused = copy_selection(
        &log.reader,
        log.encoding,
        current,
        &selection(0, 3),
        CopyLimit::default(),
        &CancellationToken::new(),
    );
    assert!(
        matches!(
            refused,
            Err(SelectionError::StaleGeneration { given, current: now })
                if given == GENERATION && now == current
        ),
        "{refused:?}"
    );
}

#[test]
fn a_file_that_became_shorter_is_an_error_not_a_shorter_copy() {
    let log = Opened::new(b"one\ntwo\nthree\n");
    must(fs::write(&log.path, b"one\n"));
    let refused = try_copy(&log, 1, 10, 100);
    assert!(
        matches!(refused, Err(SelectionError::SourceChanged { .. })),
        "{refused:?}"
    );
}

#[test]
fn a_cancelled_copy_gives_no_text() {
    let log = Opened::new(b"one\ntwo\n");
    let cancelled = CancellationToken::new();
    cancelled.cancel();
    let outcome = copy_selection(
        &log.reader,
        log.encoding,
        GENERATION,
        &selection(0, 8),
        CopyLimit::default(),
        &cancelled,
    );
    assert_eq!(must(outcome), CopyOutcome::Cancelled);
}

#[test]
fn the_limit_is_validated() {
    assert_eq!(CopyLimit::default().get(), DEFAULT_MAX_COPY_BYTES);
    assert_eq!(limit(1).get(), 1);
    assert_eq!(limit(MAX_COPY_BYTES_CEILING).get(), MAX_COPY_BYTES_CEILING);
    for bad in [0, MAX_COPY_BYTES_CEILING + 1] {
        let refused = CopyLimit::new(bad);
        assert!(
            matches!(refused, Err(SelectionError::InvalidCopyLimit { .. })),
            "{refused:?}"
        );
    }
}
