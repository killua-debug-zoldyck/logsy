use std::time::{Duration, SystemTime, UNIX_EPOCH};

use logsy_io::{ByteDigest, FileId, FileIdentity, FileSnapshot, SourceEvidence};
use logsy_model::{ByteOffset, ByteSpan};
use rusqlite::{Transaction, params};

use super::cells::{Cells, ReadFailure};

/// Windows keeps file times in steps of 100 ns, and so does the workspace.
const NANOS_PER_TICK: u128 = 100;
const TICKS_PER_SECOND: u64 = 10_000_000;

/// Writes what is known of source `id`'s file.
pub(crate) fn save_evidence(
    transaction: &Transaction<'_>,
    id: i64,
    evidence: &SourceEvidence,
) -> rusqlite::Result<()> {
    let SourceEvidence { identity, tail } = evidence;
    transaction
        .execute(
            "INSERT INTO source_evidence (source, volume, file_id, length, created, modified,
                                          tail_start, tail_end, tail_digest)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![
                id,
                // Serial numbers and digests use all 64 bits; their bits are kept.
                // Lengths were checked to fit.
                identity.id.map(|id| id.volume_serial().cast_signed()),
                identity.id.map(|id| id.file()),
                identity.snapshot.len.cast_signed(),
                identity.snapshot.created.and_then(ticks),
                identity.snapshot.modified.and_then(ticks),
                tail.span.start().get().cast_signed(),
                tail.span.end().get().cast_signed(),
                tail.value.cast_signed(),
            ],
        )
        .map(|_| ())
}

/// Reads what is known of a source's file.
pub(crate) fn read_evidence(cells: &Cells<'_, '_>) -> Result<SourceEvidence, ReadFailure> {
    let volume: Option<i64> = cells.value("volume")?;
    let file: Option<Vec<u8>> = cells.value("file_id")?;
    let id = match (volume, file.map(<[u8; 16]>::try_from)) {
        (None, None) => None,
        (Some(volume), Some(Ok(file))) => Some(FileId::from_parts(volume.cast_unsigned(), file)),
        _ => return Err(cells.problem("file_id", "it is not a file ID with its volume")),
    };
    let (start, end) = (cells.number("tail_start")?, cells.number("tail_end")?);
    let span = ByteSpan::new(ByteOffset::new(start), ByteOffset::new(end))
        .map_err(|_| cells.problem("tail_start", "it is after the end"))?;
    let digest: i64 = cells.value("tail_digest")?;
    Ok(SourceEvidence {
        identity: FileIdentity {
            id,
            snapshot: FileSnapshot {
                len: cells.number("length")?,
                created: cells.value::<Option<i64>>("created")?.and_then(instant),
                modified: cells.value::<Option<i64>>("modified")?.and_then(instant),
            },
        },
        tail: ByteDigest {
            span,
            value: digest.cast_unsigned(),
        },
    })
}

/// `time` in steps of 100 ns since 1970, or `None` beyond the years a file
/// can have, which is then an unknown time.
fn ticks(time: SystemTime) -> Option<i64> {
    let count = |duration: Duration| i64::try_from(duration.as_nanos() / NANOS_PER_TICK).ok();
    match time.duration_since(UNIX_EPOCH) {
        Ok(after) => count(after),
        Err(before) => count(before.duration())?.checked_neg(),
    }
}

fn instant(ticks: i64) -> Option<SystemTime> {
    let steps = ticks.unsigned_abs();
    // At most 999,999,900, so it fits.
    let nanos = (steps % TICKS_PER_SECOND) as u32 * NANOS_PER_TICK as u32;
    let distance = Duration::new(steps / TICKS_PER_SECOND, nanos);
    if ticks >= 0 {
        UNIX_EPOCH.checked_add(distance)
    } else {
        UNIX_EPOCH.checked_sub(distance)
    }
}
