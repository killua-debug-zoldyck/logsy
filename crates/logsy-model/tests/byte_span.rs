//! Behaviour of half-open byte spans `[start, end)`.

use logsy_model::{ByteOffset, ByteSpan, ModelError};

fn span(start: u64, end: u64) -> ByteSpan {
    ByteSpan::new(ByteOffset::new(start), ByteOffset::new(end))
        .unwrap_or_else(|error| panic!("span {start}..{end} should be valid: {error}"))
}

#[test]
fn keeps_start_and_end() {
    let span = span(10, 25);
    assert_eq!(span.start(), ByteOffset::new(10));
    assert_eq!(span.end(), ByteOffset::new(25));
}

#[test]
fn length_is_end_minus_start() {
    assert_eq!(span(10, 25).len(), 15);
}

#[test]
fn equal_start_and_end_is_an_empty_span() {
    let span = span(7, 7);
    assert!(span.is_empty());
    assert_eq!(span.len(), 0);
}

#[test]
fn rejects_start_after_end() {
    let result = ByteSpan::new(ByteOffset::new(9), ByteOffset::new(3));
    assert_eq!(
        result,
        Err(ModelError::InvalidSpan {
            start: ByteOffset::new(9),
            end: ByteOffset::new(3),
        })
    );
}

#[test]
fn contains_start_but_not_end() {
    let span = span(10, 20);
    assert!(span.contains(ByteOffset::new(10)));
    assert!(span.contains(ByteOffset::new(19)));
    assert!(!span.contains(ByteOffset::new(20)));
    assert!(!span.contains(ByteOffset::new(9)));
}

#[test]
fn empty_span_contains_nothing() {
    assert!(!span(5, 5).contains(ByteOffset::new(5)));
}

#[test]
fn supports_offsets_beyond_four_gibibytes() {
    let start = 5 * 1024 * 1024 * 1024;
    let span = span(start, u64::MAX);
    assert_eq!(span.len(), u64::MAX - start);
    assert!(span.contains(ByteOffset::new(u64::MAX - 1)));
}

#[test]
fn full_u64_range_has_maximum_length() {
    assert_eq!(span(0, u64::MAX).len(), u64::MAX);
}
