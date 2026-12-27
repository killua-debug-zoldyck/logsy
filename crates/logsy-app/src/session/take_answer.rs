use std::sync::Arc;

use logsy_io::EncodingChoice;
use logsy_model::SourceId;
use logsy_platform::WalkOptions;

use super::file_job::{FileAnswer, first_time};
use super::session_source::{Origin, SessionSource};
use crate::{
    FolderReport, FolderSources, OpenFile, ReopenedSource, RestoredBookmark, Session, SkipCause,
    SkippedSource, SourceStage, SourceTab, TabContent,
};

impl Session {
    /// Takes over what the job of `source` found.
    pub(super) fn take_answer(&mut self, source: SourceId, answer: FileAnswer) {
        match answer {
            FileAnswer::Evidence(Some(evidence)) => {
                // The history may have forgotten the source: then nobody
                // needs the evidence.
                let _ = self.history.evidence_taken(source, evidence);
            }
            // Documented on `close`: without evidence the file counts as
            // another one. A cancelled job has nobody waiting for it.
            FileAnswer::Evidence(None) | FileAnswer::Cancelled => {}
            FileAnswer::Failed(reason) => self.fail(source, reason),
            FileAnswer::File { file, bookmarks } => self.source_opened(source, file, bookmarks),
            FileAnswer::Folder(files) => self.folder_opened(source, files),
        }
    }

    fn source_opened(
        &mut self,
        source: SourceId,
        file: ReopenedSource,
        bookmarks: Option<Vec<RestoredBookmark>>,
    ) {
        let Some(slot) = self.sources.iter_mut().find(|open| open.id == source) else {
            return;
        };
        let generation = file.generation;
        slot.stage = SourceStage::Open(OpenFile {
            reader: Arc::new(file.source.reader),
            encoding: file.source.encoding,
            generation,
            changed: file.changed,
            quality: file.quality,
        });
        // It is in the history if it was open before in this session. Its
        // identifier is in use by this slot only, so neither can be refused
        // for another reason.
        if self.history.reopened(source, generation).is_err() {
            let _ = self
                .history
                .opened(source, &slot.path, slot.choice, generation);
        }
        if let Some(restored) = bookmarks {
            self.bookmarks.close_source(source);
            let _ = self.bookmarks.restore_source(source, generation, restored);
        } else if self.bookmarks.open_source(source, generation).is_err() && file.changed.is_some()
        {
            // Kept since the source was closed; its file is another one now.
            let _ = self.bookmarks.generation_changed(source, generation);
        }
        self.show_if_open(source);
    }

    /// Gives every tab of `source` that waits for it its place.
    pub(super) fn show_if_open(&mut self, source: SourceId) {
        let opened = self
            .source(source)
            .and_then(SessionSource::file)
            .map(|file| (file.generation, file.changed));
        let Some((generation, changed)) = opened else {
            return;
        };
        for tab in &mut self.tabs {
            if let TabContent::Source(tab) = &mut tab.content
                && tab.source == source
            {
                tab.source_opened(generation, changed);
            }
        }
    }

    /// Puts a tab for each file in the place of the folder's own tab.
    fn folder_opened(&mut self, folder: SourceId, files: FolderSources) {
        let Some(slot) = self.sources.iter().position(|open| open.id == folder) else {
            return;
        };
        let (over_limit, no_room) = beyond(&files, self.sources[slot].walk.as_ref());
        let mut report = FolderReport {
            folder: self.sources[slot].path.clone(),
            opened: 0,
            already_open: 0,
            skipped: Vec::new(),
            over_limit,
            no_room,
        };
        if files.sources.is_empty() {
            let reason = nothing_opened(&self.sources[slot], &files);
            self.fail(folder, reason);
            report.skipped = files.skipped;
            if !report.skipped.is_empty() {
                self.folder_reports.push(report);
            }
            return;
        }
        self.sources.remove(slot);
        let index = self
            .tabs
            .iter()
            .position(|tab| tab.source() == Some(folder))
            .unwrap_or(self.tabs.len());
        let was_active = self
            .active
            .is_some_and(|active| self.tab(active).and_then(|tab| tab.source()) == Some(folder));
        self.tabs.retain(|tab| tab.source() != Some(folder));

        report.skipped = files.skipped;
        let mut first = None;
        for file in files.sources {
            let path = file.reader.path().to_owned();
            let tab = if let Some(tab) = self.tab_of_path(&path) {
                report.already_open += 1;
                tab
            } else if self.check_room(1).is_err() {
                report.no_room += 1;
                continue;
            } else {
                let id = self.new_source_id();
                let source = SessionSource::opening(id, path, EncodingChoice::Detect, Origin::New);
                self.sources.push(source);
                let content = TabContent::Source(SourceTab::pending(id, Default::default()));
                let tab = self.insert_tab(index + report.opened, content);
                report.opened += 1;
                self.source_opened(id, first_time(file), None);
                tab
            };
            first.get_or_insert(tab);
        }
        if was_active {
            self.active = first.or(self.tabs.last().map(|tab| tab.id));
        }
        self.folder_reports.push(report);
    }
}

/// The files that were left out for the limit that the user chose, and those
/// for which there are no more tabs.
fn beyond(files: &FolderSources, walk: Option<&WalkOptions>) -> (u64, u64) {
    let is_file = |skipped: &&SkippedSource| matches!(skipped.cause, SkipCause::Open(_));
    let tried = files.sources.len() + files.skipped.iter().filter(is_file).count();
    if walk.is_some_and(|walk| tried >= walk.max_files()) {
        (files.files_over_limit, 0)
    } else {
        (0, files.files_over_limit)
    }
}

fn nothing_opened(source: &SessionSource, files: &FolderSources) -> String {
    let folder = source.path.display();
    match files.skipped.as_slice() {
        [] if source.walk.is_some() => format!("{folder} contains no file that you chose"),
        [] => format!("{folder} contains no files; subfolders are not searched"),
        [first, rest @ ..] => {
            let others = match rest.len() {
                0 => String::new(),
                more => format!(" ({more} more entries were skipped)"),
            };
            format!("no file in {folder} could be opened: {first}{others}")
        }
    }
}
