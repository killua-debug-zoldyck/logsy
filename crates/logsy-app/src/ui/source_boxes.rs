//! The boxes that choose which sources a form over all sources reads: the
//! timeline's filters and the Events chart's options.

use std::collections::BTreeSet;

use eframe::egui::{ScrollArea, Ui};
use logsy_model::SourceId;

use super::focus_mark::{follow_focus, follow_inside};
use super::{Palette, sizes};
use crate::ui::check_marks::check_box;
use crate::{DisplayText, Workbench};

/// Whether `source` is chosen by `chosen`, where `None` chooses all.
fn is_chosen(chosen: Option<&BTreeSet<SourceId>>, source: SourceId) -> bool {
    chosen.is_none_or(|chosen| chosen.contains(&source))
}

/// One box for each of `sources`, ticked if it is chosen by `chosen` unless
/// the user changed it, which `toggled` keeps, after `label` unless it is
/// empty. They scroll in an area of their own height, which follows the
/// keyboard.
pub(super) fn draw_source_boxes(
    ui: &mut Ui,
    palette: &Palette,
    (salt, label): (&str, &str),
    chosen: Option<&BTreeSet<SourceId>>,
    sources: &[(SourceId, String)],
    toggled: &mut BTreeSet<SourceId>,
) {
    if sources.is_empty() {
        return;
    }
    let mut at_source = None;
    let area = ScrollArea::vertical()
        .id_salt(salt)
        .max_height(sizes::TIMELINE_SOURCES)
        .min_scrolled_height(sizes::CONTROL_HEIGHT)
        .show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 2.0 * sizes::SPACE;
                if !label.is_empty() {
                    ui.label(label);
                }
                for (source, title) in sources {
                    let was = is_chosen(chosen, *source);
                    let mut is_on = was != toggled.contains(source);
                    let response = check_box(ui, palette, &mut is_on, title.as_str());
                    at_source = follow_focus(ui, &response, palette).or(at_source);
                    if is_on == was {
                        toggled.remove(source);
                    } else {
                        toggled.insert(*source);
                    }
                }
            });
        });
    if let Some(at) = at_source {
        follow_inside(ui, area.inner_rect, at);
    }
}

/// The sources that the boxes choose; `None` if all.
pub(super) fn applied_sources(
    chosen: Option<&BTreeSet<SourceId>>,
    sources: &[(SourceId, String)],
    toggled: &BTreeSet<SourceId>,
) -> Option<BTreeSet<SourceId>> {
    let on: BTreeSet<SourceId> = sources
        .iter()
        .map(|(source, _)| *source)
        .filter(|source| is_chosen(chosen, *source) != toggled.contains(source))
        .collect();
    (on.len() < sources.len()).then_some(on)
}

/// The sources that have a profile, each with its title.
pub(super) fn chosen_sources(workbench: &Workbench) -> Vec<(SourceId, String)> {
    let session = workbench.session();
    let mut titles = session.source_titles();
    let sources = session.sources().iter();
    sources
        .filter(|source| source.reading().profile.is_some())
        .map(|source| {
            let title = titles.remove(&source.id()).unwrap_or_default();
            let title = DisplayText::new(&title, 0, 200).text().to_owned();
            (source.id(), title)
        })
        .collect()
}
