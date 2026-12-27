use std::sync::Arc;

use logsy_model::SourceId;

use super::session_source::SessionSource;
use crate::{
    Bookmarks, OpenFile, Session, SourceNow, SourceStage, SourceTab, TabContent, TabId, TabPlace,
};

impl Session {
    /// Takes over what the live driver says about `source`. A new file
    /// generation reaches the source, its bookmarks and every tab on it here,
    /// together; places in the old one become stale and stay where they were.
    pub(crate) fn catch_up(&mut self, source: SourceId, now: &SourceNow) {
        let generation = now.index.generation();
        let Some(slot) = self.sources.iter_mut().find(|open| open.id == source) else {
            return;
        };
        let SourceStage::Open(file) = &slot.stage else {
            return;
        };
        if generation < file.generation {
            // Said before the source was closed and opened again.
            return;
        }
        if generation > file.generation
            && let Ok(encoding) = now.index.index(generation).map(|index| index.encoding())
        {
            slot.stage = SourceStage::Open(OpenFile {
                reader: Arc::clone(&now.reader),
                encoding,
                generation,
                changed: now.reset,
                quality: file.quality,
            });
            // Refused only if the bookmarks were on this generation already.
            let _ = self.bookmarks.generation_changed(source, generation);
        }
        for tab in &mut self.tabs {
            if let TabContent::Source(tab) = &mut tab.content
                && tab.source == source
                && let TabPlace::Ready { follow, .. } = &mut tab.place
            {
                follow.catch_up(&now.live, now.reset);
            }
        }
    }

    /// A tab of raw lines, to change it, with its source and all bookmarks.
    pub(crate) fn tab_with_source(
        &mut self,
        tab: TabId,
    ) -> Option<(&mut SourceTab, &SessionSource, &Bookmarks)> {
        let tab = self.tabs.iter_mut().find(|open| open.id == tab)?;
        let TabContent::Source(tab) = &mut tab.content else {
            return None;
        };
        let source = self.sources.iter().find(|open| open.id == tab.source)?;
        Some((tab, source, &self.bookmarks))
    }
}
