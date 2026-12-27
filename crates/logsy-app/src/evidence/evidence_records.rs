//! The bookmarked records of an export or a preview, as they were when the
//! user asked: taken on the UI thread and found in a task.

use std::sync::Arc;

use logsy_index::{FollowedIndex, LineScanner};
use logsy_io::{DEFAULT_MAX_READ_LEN, PositionedReader, ResolvedEncoding};
use logsy_model::{CancellationToken, EventRef, FileGeneration, SourceId};
use logsy_workspace::EvidenceSource;

use super::marked_event::event_of;
use crate::Marked;

/// A source of bookmarked records, as it was when the user asked.
pub(crate) struct JobSource {
    pub(crate) source: SourceId,
    pub(crate) generation: FileGeneration,
    pub(crate) reader: Arc<PositionedReader>,
    pub(crate) encoding: ResolvedEncoding,
    /// A snapshot: lines appended later are not in it.
    pub(crate) index: FollowedIndex,
}

/// The bookmarks to export and their sources.
pub(crate) struct EvidenceRecords {
    pub(crate) sources: Vec<JobSource>,
    /// In the order of the list of bookmarks. Bounded by the bookmark limit.
    pub(crate) marked: Vec<Marked>,
}

impl EvidenceRecords {
    /// The record of every bookmark, or `None` if `cancel` stopped it.
    /// Nothing is written.
    ///
    /// # Errors
    ///
    /// Says why a record cannot be found.
    pub(crate) fn find(&self, cancel: &CancellationToken) -> Result<Option<Vec<EventRef>>, String> {
        let mut records = Vec::with_capacity(self.marked.len());
        for marked in &self.marked {
            if cancel.is_cancelled() {
                return Ok(None);
            }
            match self.record(*marked, cancel) {
                Ok(record) => records.push(record),
                // A cancelled lookup fails; it was not refused.
                Err(_) if cancel.is_cancelled() => return Ok(None),
                Err(why) => return Err(why),
            }
        }
        Ok(Some(records))
    }

    /// The sources as the engine reads them.
    pub(crate) fn evidence_sources(&self) -> Vec<EvidenceSource<'_>> {
        let sources = self.sources.iter().map(|one| EvidenceSource {
            reader: &one.reader,
            encoding: one.encoding,
            source: one.source,
            generation: one.generation,
        });
        sources.collect()
    }

    fn record(&self, marked: Marked, cancel: &CancellationToken) -> Result<EventRef, String> {
        let source = marked.position().source;
        let one = self.sources.iter().find(|one| one.source == source);
        let one = one.ok_or("a bookmarked file was closed")?;
        let chunk = DEFAULT_MAX_READ_LEN.min(one.reader.limits().max_read_len());
        let scanner = LineScanner::new(chunk).map_err(|error| error.to_string())?;
        let mut scanner = scanner.cancelled_by(cancel.clone());
        event_of(marked, &one.index, &one.reader, &mut scanner)
    }
}
