//! The sources as a task over all of them takes them: the timeline's build
//! and the Events chart's count.

use crate::source_reading::SourceToRead;
use crate::{SourceStage, Workbench};

impl Workbench {
    /// Every source, with the name of its first tab.
    pub(super) fn sources_to_read(&self) -> Vec<SourceToRead> {
        let mut titles = self.session.source_titles();
        let sources = self.session.sources().iter();
        sources
            .map(|source| SourceToRead {
                source: source.id(),
                label: titles
                    .remove(&source.id())
                    .unwrap_or_else(|| source.label().to_owned()),
                reading: source.reading().clone(),
                is_opening: matches!(source.stage(), SourceStage::Opening),
                file: match source.stage() {
                    SourceStage::Open(file) => Ok(file.clone()),
                    SourceStage::Failed { reason } => Err(reason.clone()),
                    SourceStage::Opening => Err("it is still being opened".to_owned()),
                },
            })
            .collect()
    }

    /// Whether some source has a profile and none with one is still being
    /// opened: then a task that reads them all can start by itself.
    pub(super) fn are_chosen_sources_ready(&self) -> bool {
        let chosen = || {
            let sources = self.session.sources().iter();
            sources.filter(|source| source.reading().profile.is_some())
        };
        chosen().next().is_some()
            && !chosen().any(|source| matches!(source.stage(), SourceStage::Opening))
    }
}
