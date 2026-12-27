//! Logical events: the full byte span and physical line range of one
//! record.

use logsy_model::{
    ByteOffset, ByteSpan, EventRef, FileGeneration, LineRange, ModelError, Provenance, SourceId,
};

fn span(start: u64, end: u64) -> ByteSpan {
    ByteSpan::new(ByteOffset::new(start), ByteOffset::new(end))
        .unwrap_or_else(|error| panic!("span {start}..{end} should be valid: {error}"))
}

fn lines(first: u64, count: u64) -> LineRange {
    LineRange::new(first, count)
        .unwrap_or_else(|error| panic!("lines {first}+{count} should be valid: {error}"))
}

#[test]
fn a_line_range_has_first_last_and_count() {
    let range = lines(10, 3);

    assert_eq!(range.first(), 10);
    assert_eq!(range.count(), 3);
    assert_eq!(range.last(), 12);
    assert!(range.contains(12));
    assert!(!range.contains(13));
    assert!(!range.contains(9));
}

#[test]
fn line_ranges_are_one_based_and_not_empty() {
    assert_eq!(
        LineRange::new(0, 1),
        Err(ModelError::InvalidLineRange { first: 0, count: 1 })
    );
    assert_eq!(
        LineRange::new(1, 0),
        Err(ModelError::InvalidLineRange { first: 1, count: 0 })
    );
    assert_eq!(
        LineRange::new(u64::MAX, 2),
        Err(ModelError::InvalidLineRange {
            first: u64::MAX,
            count: 2
        })
    );
    assert_eq!(lines(u64::MAX, 1).last(), u64::MAX);
}

#[test]
fn an_event_keeps_its_provenance_and_lines() {
    let provenance = Provenance::new(SourceId::from_raw(4), FileGeneration::FIRST, span(100, 250));
    let event = EventRef::new(provenance, lines(7, 4));

    assert_eq!(event.provenance(), provenance);
    assert_eq!(event.span(), span(100, 250));
    assert_eq!(event.lines(), lines(7, 4));
}

#[test]
fn events_order_by_source_generation_and_position() {
    let at = |source, start| {
        EventRef::new(
            Provenance::new(
                SourceId::from_raw(source),
                FileGeneration::FIRST,
                span(start, start + 5),
            ),
            lines(1, 1),
        )
    };

    assert!(at(1, 50) < at(1, 60));
    assert!(at(1, 60) < at(2, 0));
}

#[test]
fn invalid_line_ranges_explain_themselves() {
    let message = ModelError::InvalidLineRange { first: 0, count: 1 }.to_string();

    assert!(message.contains("line"), "{message}");
}
