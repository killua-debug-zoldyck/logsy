//! Behaviour of source identifiers.

use logsy_model::SourceId;

#[test]
fn round_trips_raw_value() {
    assert_eq!(SourceId::from_raw(u64::MAX).get(), u64::MAX);
}

#[test]
fn equal_only_for_equal_raw_values() {
    assert_eq!(SourceId::from_raw(7), SourceId::from_raw(7));
    assert_ne!(SourceId::from_raw(7), SourceId::from_raw(8));
}
