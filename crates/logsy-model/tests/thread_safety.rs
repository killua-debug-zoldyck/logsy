//! Contract types cross worker threads and bounded channels by value.

use logsy_model::{
    ByteOffset, ByteSpan, EventRef, FileGeneration, LineRange, ModelError, Provenance, SourceId,
};

fn assert_sendable_value<T: Copy + Send + Sync + 'static>() {}

#[test]
fn contract_types_are_plain_values_shareable_across_threads() {
    assert_sendable_value::<SourceId>();
    assert_sendable_value::<FileGeneration>();
    assert_sendable_value::<ByteOffset>();
    assert_sendable_value::<ByteSpan>();
    assert_sendable_value::<Provenance>();
    assert_sendable_value::<LineRange>();
    assert_sendable_value::<EventRef>();
}

#[test]
fn errors_are_sendable_across_threads() {
    fn assert_sendable_error<T: std::error::Error + Send + Sync + 'static>() {}
    assert_sendable_error::<ModelError>();
}
