//! Error messages must be actionable and name the values involved.

use std::error::Error;

use logsy_model::{ByteOffset, ByteSpan, FileGeneration, ModelError};

#[test]
fn invalid_span_message_names_both_offsets() {
    let error = ByteSpan::new(ByteOffset::new(9), ByteOffset::new(3))
        .expect_err("start after end must be rejected");
    let message = error.to_string();

    assert!(message.contains('9'), "message was: {message}");
    assert!(message.contains('3'), "message was: {message}");
}

#[test]
fn generation_overflow_message_mentions_generation() {
    let error = FileGeneration::from_raw(u32::MAX)
        .checked_next()
        .expect_err("the last generation has no successor");

    assert!(error.to_string().contains("generation"));
}

#[test]
fn is_a_standard_error_without_a_source() {
    let error: &dyn Error = &ModelError::GenerationOverflow;
    assert!(error.source().is_none());
}
