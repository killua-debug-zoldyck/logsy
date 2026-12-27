use logsy_model::{
    ByteOffset, ByteSpan, EventRef, FileGeneration, LineRange, Provenance, SourceId,
};
use logsy_parser::UtcTimestamp;

use crate::BenchError;

/// 2026-03-01 00:00:00 UTC.
const BASE_SECONDS: i64 = 1_772_323_200;

/// Bytes of one synthetic event, terminator included.
const EVENT_LEN: u64 = 100;

/// `millis` after a fixed start.
pub(crate) fn at_millis(millis: u64) -> Result<UtcTimestamp, BenchError> {
    i64::try_from(millis / 1000)
        .ok()
        .and_then(|seconds| BASE_SECONDS.checked_add(seconds))
        .and_then(|seconds| UtcTimestamp::from_unix(seconds, (millis % 1000) as u32 * 1_000_000))
        .ok_or_else(|| BenchError::invalid("too many synthetic events: their times overflow"))
}

/// The `index`-th single-line event of `source`.
pub(crate) fn event(source: u32, index: u64) -> Result<EventRef, BenchError> {
    let overflow = || BenchError::invalid("too many synthetic events: their offsets overflow");
    let start = index.checked_mul(EVENT_LEN).ok_or_else(overflow)?;
    let end = start.checked_add(EVENT_LEN - 1).ok_or_else(overflow)?;
    let span =
        ByteSpan::new(ByteOffset::new(start), ByteOffset::new(end)).map_err(|_| overflow())?;
    let lines = LineRange::new(index + 1, 1).map_err(|_| overflow())?;
    let provenance = Provenance::new(
        SourceId::from_raw(source.into()),
        FileGeneration::FIRST,
        span,
    );
    Ok(EventRef::new(provenance, lines))
}
