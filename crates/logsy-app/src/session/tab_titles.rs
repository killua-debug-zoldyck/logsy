use std::collections::BTreeMap;
use std::path::{Component, Path};

use logsy_model::SourceId;

use crate::{Session, SessionSource, TabContent, TabId};

impl Session {
    /// The title of each tab, in their order: the name of the source, with as
    /// much of its folder as tells it from another source of the same name,
    /// and a number for a second tab on the same source.
    pub fn tab_titles(&self) -> Vec<(TabId, String)> {
        let mut same_name: BTreeMap<String, Vec<&SessionSource>> = BTreeMap::new();
        for source in self.sources() {
            let name = source.label().to_lowercase();
            same_name.entry(name).or_default().push(source);
        }
        let mut names = BTreeMap::new();
        for sources in same_name.values() {
            let depth = folders_needed(sources);
            for source in sources {
                let name = match folders(source.path(), depth) {
                    folder if folder.is_empty() => source.label().to_owned(),
                    folder => format!("{} ({folder})", source.label()),
                };
                names.insert(source.id(), name);
            }
        }
        let mut tabs_on = BTreeMap::new();
        self.tabs()
            .iter()
            .map(|tab| {
                let title = match tab.content() {
                    TabContent::Timeline(_) => "Timeline".to_owned(),
                    TabContent::Metrics(_) => "Metrics".to_owned(),
                    TabContent::Source(shown) => {
                        let name = names.get(&shown.source()).cloned().unwrap_or_default();
                        let count = tabs_on.entry(shown.source()).or_insert(0);
                        *count += 1;
                        match *count {
                            1 => name,
                            number => format!("{name} #{number}"),
                        }
                    }
                };
                (tab.id(), title)
            })
            .collect()
    }
}

impl Session {
    /// Every source with the title of its first tab, which tells it from the
    /// others.
    pub(crate) fn source_titles(&self) -> BTreeMap<SourceId, String> {
        let mut titles = BTreeMap::new();
        for (tab, title) in self.tab_titles() {
            if let Some(source) = self.tab(tab).and_then(|tab| tab.source()) {
                titles.entry(source).or_insert(title);
            }
        }
        titles
    }
}

/// How many folders tell `sources` apart: none for a single one, and all of
/// them if even those are the same.
fn folders_needed(sources: &[&SessionSource]) -> usize {
    if sources.len() < 2 {
        return 0;
    }
    let most = sources.iter().map(|source| parents(source.path()).len());
    let most = most.max().unwrap_or(0);
    (1..most)
        .find(|depth| {
            let mut seen: Vec<String> = sources
                .iter()
                .map(|source| folders(source.path(), *depth).to_lowercase())
                .collect();
            seen.sort();
            seen.windows(2).all(|pair| pair[0] != pair[1])
        })
        .unwrap_or(most)
}

/// The last `depth` folders of the file at `path`.
fn folders(path: &Path, depth: usize) -> String {
    let parents = parents(path);
    parents[parents.len().saturating_sub(depth)..].join("\\")
}

fn parents(path: &Path) -> Vec<String> {
    path.parent()
        .into_iter()
        .flat_map(Path::components)
        .filter(|part| *part != Component::RootDir)
        .map(|part| part.as_os_str().to_string_lossy().into_owned())
        .collect()
}
