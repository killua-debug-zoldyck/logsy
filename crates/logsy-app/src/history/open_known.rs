use std::path::Path;

use logsy_io::{
    EncodingChoice, PositionedReader, ReadError, ReadLimits, ResetReason, SourceEvidence,
    detect_source_encoding,
};
use logsy_model::{CancellationToken, FileGeneration};

use crate::{OpenedSource, ReopenOutcome, ReopenedSource};

/// A file that was open before, in this session or an earlier one.
pub(crate) struct KnownFile<'a> {
    pub(crate) path: &'a Path,
    pub(crate) choice: EncodingChoice,
    pub(crate) generation: FileGeneration,
    pub(crate) evidence: Option<&'a SourceEvidence>,
}

/// Opens `known` again and decides whether it is still the same file, so that
/// its generation and every position in it hold, or the next one.
pub(crate) fn open_known(
    known: &KnownFile<'_>,
    limits: ReadLimits,
    cancel: &CancellationToken,
) -> Result<ReopenOutcome, ReadError> {
    if cancel.is_cancelled() {
        return Ok(ReopenOutcome::Cancelled);
    }
    let reader = PositionedReader::open(known.path, limits)?;
    if cancel.is_cancelled() {
        return Ok(ReopenOutcome::Cancelled);
    }
    let check = known
        .evidence
        .map(|evidence| evidence.check(&reader))
        .transpose()?;
    let changed = check.map_or(Some(ResetReason::Reopened), |check| check.changed);
    let generation = match changed {
        Some(_) => known.generation.checked_next()?,
        None => known.generation,
    };
    let encoding = detect_source_encoding(&reader, known.choice)?;
    Ok(ReopenOutcome::Reopened(ReopenedSource {
        source: OpenedSource { reader, encoding },
        generation,
        changed,
        quality: check.map(|check| check.quality),
    }))
}
