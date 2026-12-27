use logsy_io::PathReach;
use logsy_workspace::{SavedInvestigation, SavedTab};

// All references in a validated investigation are positional.
pub(super) fn omit_network(saved: &mut SavedInvestigation) -> bool {
    let mut next = 0;
    let map: Vec<_> = saved
        .paths()
        .map(|(_, reach)| {
            (reach != PathReach::Network).then(|| {
                next += 1;
                next - 1
            })
        })
        .collect();
    if next == map.len() {
        return false;
    }
    let mut keep = map.iter();
    saved
        .sources
        .retain(|_| keep.next().is_some_and(Option::is_some));
    let remap = |id: &mut usize| match map[*id] {
        Some(new) => {
            *id = new;
            true
        }
        None => false,
    };
    saved.bookmarks.retain_mut(|mark| remap(&mut mark.source));
    let active = saved.active_tab.take();
    let mut index = 0;
    let mut retained = 0;
    saved.tabs.retain_mut(|tab| {
        let keep = match tab {
            SavedTab::Source { source, .. } => remap(source),
            SavedTab::Timeline(view) => {
                if let Some(ids) = &mut view.sources {
                    ids.retain_mut(remap)
                }
                true
            }
        };
        if keep && active == Some(index) {
            saved.active_tab = Some(retained)
        }
        index += 1;
        retained += usize::from(keep);
        keep
    });
    true
}
