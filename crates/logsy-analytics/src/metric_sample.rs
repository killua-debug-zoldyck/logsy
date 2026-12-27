use logsy_model::{ByteSpan, EventRef};
use logsy_parser::NormalizedTimestamp;

use crate::MetricValue;

/// One timestamped metric value, linked exactly to where it came
/// from: its event (source, file generation, byte span and lines) and the
/// original bytes of the value inside it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MetricSample {
    /// The event the value was read from.
    pub event: EventRef,
    /// The event's time on the UTC timeline, with how it was placed
    /// (daylight-saving resolution, inferred year).
    pub timestamp: NormalizedTimestamp,
    /// The value.
    pub value: MetricValue,
    /// The value's original bytes in the source, inside the event's span.
    pub value_span: ByteSpan,
}
