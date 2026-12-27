use logsy_io::SourceEvidence;
use logsy_model::{CancellationToken, FileGeneration, SourceId};
use logsy_workspace::{SavedInvestigation, SavedSource, SavedTab};

use crate::{OpenFile, Session, SessionSource, TabContent, saved_bookmarks};

/// A session as it was at one moment, to be saved by a task.
#[derive(Debug)]
pub struct SessionSnapshot {
    investigation: SavedInvestigation,
    /// The open files of the sources, in the same order.
    files: Vec<Option<(SourceId, OpenFile)>>,
}

impl Session {
    /// What is open now, without reading any file. Let a task finish it with
    /// [`SessionSnapshot::into_investigation`].
    ///
    /// Sources that failed to open, and tabs that Logsy cannot show yet, are
    /// part of it. Closed ones are not, nor the Events chart tab, which a
    /// workspace has no place for (ADR 0021). The shown tab is saved as shown
    /// if it is saved.
    pub fn snapshot(&self) -> SessionSnapshot {
        let ids: Vec<_> = self.sources.iter().map(|source| source.id).collect();
        let place = |source| ids.iter().position(|id| *id == source);
        let tabs: Vec<_> = self
            .tabs
            .iter()
            .filter_map(|tab| {
                let saved = match &tab.content {
                    // A tab's source is always among the sources.
                    TabContent::Source(shown) => SavedTab::Source {
                        source: place(shown.source)?,
                        view: shown.saved(),
                    },
                    TabContent::Timeline(shown) => SavedTab::Timeline(shown.saved(&ids)),
                    TabContent::Metrics(_) => return None,
                };
                Some((tab.id, saved))
            })
            .collect();
        SessionSnapshot {
            investigation: SavedInvestigation {
                sources: self.sources.iter().map(saved_source).collect(),
                // Among the saved tabs, not among all.
                active_tab: self
                    .active
                    .and_then(|active| tabs.iter().position(|(tab, _)| *tab == active)),
                tabs: tabs.into_iter().map(|(_, saved)| saved).collect(),
                bookmarks: saved_bookmarks(&self.bookmarks, &ids),
            },
            files: self
                .sources
                .iter()
                .map(|source| source.file().map(|file| (source.id, file.clone())))
                .collect(),
        }
    }
}

impl SessionSnapshot {
    /// Remembers what each open file is, so that it is recognised later.
    /// `None` if `cancel` was cancelled.
    ///
    /// It reads file evidence and missing bookmark digests on a worker.
    /// A file that cannot be read any more is saved without evidence, and
    /// counts as another one when the investigation is restored.
    pub fn into_investigation(self, cancel: &CancellationToken) -> Option<SavedInvestigation> {
        self.finish(cancel, false).ok()
    }

    /// Interactive saves refuse incomplete evidence instead of silently
    /// turning previously usable positions into unverified ones.
    pub(crate) fn for_save(self, cancel: &CancellationToken) -> Result<SavedInvestigation, String> {
        self.finish(cancel, true)
    }

    fn finish(
        mut self,
        cancel: &CancellationToken,
        strict: bool,
    ) -> Result<SavedInvestigation, String> {
        for (source, file) in self.investigation.sources.iter_mut().zip(&self.files) {
            if cancel.is_cancelled() {
                return Err("Save cancelled".into());
            }
            if let Some((_, file)) = file {
                source.evidence = match SourceEvidence::of(&file.reader) {
                    Ok(evidence) => Some(evidence),
                    Err(error) if strict => {
                        return Err(format!(
                            "Save stopped. Cannot read evidence for {}: {error}",
                            source.path.display()
                        ));
                    }
                    Err(_) => None,
                };
            }
        }
        for bookmark in &mut self.investigation.bookmarks {
            if cancel.is_cancelled() {
                return Err("Save cancelled".into());
            }
            if bookmark.digest.is_some() || bookmark.rewritten {
                continue;
            }
            let Some((id, file)) = &self.files[bookmark.source] else {
                continue;
            };
            let marked = crate::investigation::marked(bookmark.mark, *id);
            if marked.position().generation == file.generation {
                let digest = crate::mark_digest(&file.reader, file.encoding, marked);
                if strict && !matches!(digest, Ok(Some(_))) {
                    let path = &self.investigation.sources[bookmark.source].path;
                    let reason = digest
                        .err()
                        .map_or_else(|| "bytes no longer present".to_owned(), |e| e.to_string());
                    return Err(format!(
                        "Save stopped. Cannot read bookmark on line {} of {}: {reason}",
                        marked.position().line,
                        path.display()
                    ));
                }
                bookmark.digest = digest.ok().flatten();
            }
        }
        Ok(self.investigation)
    }
}

/// `source` without evidence, unless it was restored and is not open: then
/// with what the investigation it came from knew.
fn saved_source(source: &SessionSource) -> SavedSource {
    let saved = source.saved();
    let file = source.file();
    SavedSource {
        path: source.path.clone(),
        label: source.label.clone(),
        encoding: source.choice,
        profile: source.reading.profile.clone(),
        time_zone: source.reading.time_zone.clone(),
        reference_year: source.reading.reference_year,
        generation: match (file, saved) {
            (Some(file), _) => file.generation,
            (None, Some(saved)) => saved.generation,
            (None, None) => FileGeneration::FIRST,
        },
        evidence: match file {
            Some(_) => None,
            None => saved.and_then(|saved| saved.evidence),
        },
    }
}
