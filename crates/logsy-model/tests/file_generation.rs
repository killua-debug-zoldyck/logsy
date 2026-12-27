//! Behaviour of file generations: one identity of a source over time.

use logsy_model::{FileGeneration, ModelError};

#[test]
fn first_generation_is_zero() {
    assert_eq!(FileGeneration::FIRST.get(), 0);
}

#[test]
fn next_generation_is_later() {
    let next = FileGeneration::FIRST
        .checked_next()
        .unwrap_or_else(|error| panic!("second generation should exist: {error}"));
    assert_eq!(next.get(), 1);
    assert!(next > FileGeneration::FIRST);
}

#[test]
fn reports_overflow_instead_of_wrapping() {
    let last = FileGeneration::from_raw(u32::MAX);
    assert_eq!(last.checked_next(), Err(ModelError::GenerationOverflow));
}
