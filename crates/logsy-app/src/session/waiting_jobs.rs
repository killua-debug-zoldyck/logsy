use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::Arc;

use logsy_io::PositionedReader;
use logsy_model::SourceId;

use super::file_job::FileJob;
use super::session_source::Origin;
use crate::Session;

/// A job that has not started. What exactly it does is decided when it starts:
/// an earlier job of the same source can change that.
pub(super) enum Waiting {
    /// Open the source as its origin says.
    Open,
    /// Take evidence of a file that was closed. It holds the file open.
    Evidence {
        path: PathBuf,
        reader: Arc<PositionedReader>,
    },
}

impl Session {
    /// Starts every waiting job that may start, oldest first.
    pub(super) fn start_waiting(&mut self) {
        let mut later = VecDeque::new();
        while let Some((source, waiting)) = self.waiting.pop_front() {
            let path = match &waiting {
                Waiting::Evidence { path, .. } => Some(path.clone()),
                Waiting::Open => self.source(source).map(|source| source.path.clone()),
            };
            let Some(path) = path else {
                continue;
            };
            if !self.jobs.has_room(source, &path) {
                later.push_back((source, waiting));
                continue;
            }
            let Some(job) = self.job_for(source, waiting) else {
                continue;
            };
            if let Err(error) = self.jobs.run(source, &path, job) {
                self.fail(source, error.to_string());
            }
        }
        self.waiting = later;
    }

    fn job_for(&self, source: SourceId, waiting: Waiting) -> Option<FileJob> {
        let limits = self.reads;
        if let Waiting::Evidence { reader, .. } = waiting {
            return Some(FileJob::TakeEvidence { reader });
        }
        let source = self.source(source)?;
        let open = || FileJob::Open {
            path: source.path.clone(),
            choice: source.choice,
            limits,
            // The tab of the folder itself makes room for one file.
            room: self.limit.get().saturating_sub(self.tabs.len()) + 1,
            walk: source.walk.clone(),
        };
        Some(match &source.origin {
            Origin::New => open(),
            Origin::History => match self.history.entry(source.id) {
                Some(entry) => FileJob::Reopen {
                    entry: entry.clone(),
                    limits,
                },
                None => open(),
            },
            Origin::Saved {
                investigation,
                place,
            } => FileJob::Restore {
                investigation: Arc::clone(investigation),
                place: *place,
                source: source.id,
                limits,
            },
        })
    }
}
