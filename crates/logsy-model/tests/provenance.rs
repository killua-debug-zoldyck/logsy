//! Behaviour of provenance: source, file generation and byte span.

use logsy_model::{ByteOffset, ByteSpan, FileGeneration, Provenance, SourceId};

fn span(start: u64, end: u64) -> ByteSpan {
    ByteSpan::new(ByteOffset::new(start), ByteOffset::new(end))
        .unwrap_or_else(|error| panic!("span {start}..{end} should be valid: {error}"))
}

#[test]
fn keeps_source_generation_and_span() {
    let source = SourceId::from_raw(3);
    let provenance = Provenance::new(source, FileGeneration::FIRST, span(0, 42));

    assert_eq!(provenance.source(), source);
    assert_eq!(provenance.generation(), FileGeneration::FIRST);
    assert_eq!(provenance.span(), span(0, 42));
}

#[test]
fn same_bytes_in_different_generations_are_different_evidence() {
    let source = SourceId::from_raw(3);
    let second = FileGeneration::FIRST
        .checked_next()
        .unwrap_or_else(|error| panic!("second generation should exist: {error}"));

    let before_rotation = Provenance::new(source, FileGeneration::FIRST, span(0, 42));
    let after_rotation = Provenance::new(source, second, span(0, 42));

    assert_ne!(before_rotation, after_rotation);
}

#[test]
fn same_bytes_in_different_sources_are_different_evidence() {
    let first = Provenance::new(SourceId::from_raw(1), FileGeneration::FIRST, span(0, 42));
    let second = Provenance::new(SourceId::from_raw(2), FileGeneration::FIRST, span(0, 42));

    assert_ne!(first, second);
}
