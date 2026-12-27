use logsy_model::SourceId;
use logsy_workspace::{SavedSelection, SavedSourceView};

use crate::{FollowView, Selection};

/// What a tab of raw lines shows, for a workspace.
/// [`LiveSource::restored`](crate::LiveSource::restored) and
/// [`restored_selection`] bring it back.
pub fn saved_source_view(view: &FollowView, selection: Option<&Selection>) -> SavedSourceView {
    SavedSourceView {
        paused: view.saved_pause(),
        selection: selection.map(|selection| SavedSelection {
            generation: selection.generation(),
            anchor: selection.anchor(),
            active: selection.active(),
        }),
    }
}

/// The selection of a saved tab, in `source` of this session. It keeps the
/// generation it was made in: in a file that changed since, it is stale and
/// copying it is refused.
pub fn restored_selection(saved: &SavedSourceView, source: SourceId) -> Option<Selection> {
    let selection = saved.selection?;
    Some(Selection::new(
        source,
        selection.generation,
        selection.anchor,
        selection.active,
    ))
}
