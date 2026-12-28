//! The filters of the timeline. They act when they are applied, because each
//! change reads the files again.

use std::collections::BTreeSet;

use eframe::egui::accesskit::Live;
use eframe::egui::{Id, TextEdit, Ui};
use logsy_model::SourceId;
use logsy_parser::{Severity, SeverityFilter};
use logsy_search::CaseSensitivity;

use crate::time_range_input;
use crate::ui::check_marks::check_box;
use crate::ui::entered::is_entered;
use crate::ui::focus_mark::follow_focus;
use crate::ui::source_boxes::{applied_sources, chosen_sources, draw_source_boxes};
use crate::ui::{Palette, sizes};
use crate::{
    DisplayText, SearchInput, TabContent, TabId, TextChange, TimelineFilterChange, TimelineTab,
    Workbench, parse_time_range,
};

/// The levels, and at the end the events without one.
const LEVELS: usize = Severity::ALL.len() + 1;

/// What is entered and not applied yet.
#[derive(Default)]
pub(super) struct FilterForm {
    /// The filters that the fields were filled from.
    loaded: Option<(TabId, TimelineTab)>,
    /// The sources whose box the user changed.
    toggled: BTreeSet<SourceId>,
    levels: [bool; LEVELS],
    from: String,
    to: String,
    text: SearchInput,
    /// Whether the text filter that is on was entered here.
    has_applied_text: bool,
    /// Why nothing was applied.
    problem: Option<String>,
}

#[derive(Default)]
struct Asked {
    applies: bool,
    clears: bool,
    clears_text: bool,
}

impl FilterForm {
    pub(super) fn draw(&mut self, ui: &mut Ui, palette: &Palette, workbench: &mut Workbench) {
        let Some(tab) = workbench.timeline().map(|active| active.tab()) else {
            return;
        };
        let Some(TabContent::Timeline(filter)) =
            workbench.session().tab(tab).map(|tab| tab.content())
        else {
            return;
        };
        let filter = filter.clone();
        self.load(tab, &filter);
        let sources = chosen_sources(workbench);
        let mut asked = Asked::default();
        self.draw_boxes(ui, palette, &filter, &sources);
        self.draw_fields(ui, palette, &filter, &mut asked);
        let change = if asked.applies {
            self.change(&filter, &sources)
        } else if asked.clears {
            *self = Self::default();
            Some(TimelineFilterChange {
                text: TextChange::Clear,
                ..TimelineFilterChange::default()
            })
        } else if asked.clears_text {
            self.text.text.clear();
            self.has_applied_text = false;
            Some(TimelineFilterChange {
                sources: filter.sources,
                time: filter.time,
                severity: filter.severity,
                text: TextChange::Clear,
            })
        } else {
            None
        };
        if let Some(change) = change {
            workbench.set_timeline_filter(change);
        }
        if asked.applies || asked.clears || asked.clears_text {
            ui.ctx().request_repaint();
        }
    }

    /// Says why nothing was applied, outside what scrolls.
    pub(super) fn draw_problem(&self, ui: &mut Ui) {
        if let Some(problem) = &self.problem {
            let label = ui.label(problem);
            ui.ctx()
                .accesskit_node_builder(label.id, |node| node.set_live(Live::Polite));
        }
    }

    /// Fills the fields when the filters are others than the ones they show.
    fn load(&mut self, tab: TabId, filter: &TimelineTab) {
        // The place in the list is no filter, and the text is kept as typed.
        let filter = TimelineTab {
            at: None,
            text: None,
            ..filter.clone()
        };
        if self.loaded.as_ref() == Some(&(tab, filter.clone())) {
            return;
        }
        if self.loaded.as_ref().is_none_or(|(of, _)| *of != tab) {
            *self = Self::default();
        }
        self.toggled.clear();
        let mut levels = Severity::ALL.map(Some).to_vec();
        levels.push(None);
        for (shown, level) in self.levels.iter_mut().zip(levels) {
            *shown = filter.severity.is_none_or(|one| one.allows(level));
        }
        (self.from, self.to) = filter.time.map(time_range_input).unwrap_or_default();
        self.problem = None;
        self.loaded = Some((tab, filter));
    }

    fn draw_boxes(
        &mut self,
        ui: &mut Ui,
        palette: &Palette,
        filter: &TimelineTab,
        sources: &[(SourceId, String)],
    ) {
        let chosen = filter.sources.as_ref();
        let salt = "timeline filter sources";
        draw_source_boxes(ui, palette, salt, chosen, sources, &mut self.toggled);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 2.0 * sizes::SPACE;
            ui.label("Severities:");
            let names = Severity::ALL.map(Severity::name);
            let names = names.into_iter().chain(["no level"]);
            for (shown, name) in self.levels.iter_mut().zip(names) {
                let response = check_box(ui, palette, shown, name);
                follow_focus(ui, &response, palette);
            }
        });
    }

    fn draw_fields(
        &mut self,
        ui: &mut Ui,
        palette: &Palette,
        filter: &TimelineTab,
        asked: &mut Asked,
    ) {
        let mut entered = false;
        ui.horizontal_wrapped(|ui| {
            let mut field = |ui: &mut Ui, text: &mut String, hint: &str, name: &str, width| {
                let field = TextEdit::singleline(text)
                    .id(Id::unique(("timeline filter", hint)))
                    .hint_text(hint)
                    .desired_width(width);
                let response = ui.add(field).accessible_name(name);
                follow_focus(ui, &response, palette);
                entered |= is_entered(ui, &response);
            };
            let time = sizes::TIME_FIELD;
            field(
                ui,
                &mut self.from,
                "From (UTC)",
                "Events from this time on, in UTC: YYYY-MM-DD HH:MM",
                time,
            );
            field(
                ui,
                &mut self.to,
                "Before (UTC)",
                "Events before this time, in UTC: YYYY-MM-DD HH:MM",
                time,
            );
            field(
                ui,
                &mut self.text.text,
                "Text in the event",
                "Text in the event",
                sizes::SEARCH_FIELD,
            );
            let mut is_exact = self.text.case == CaseSensitivity::Sensitive;
            let case = check_box(ui, palette, &mut is_exact, "Match case");
            follow_focus(ui, &case, palette);
            self.text.case = if is_exact {
                CaseSensitivity::Sensitive
            } else {
                CaseSensitivity::Insensitive
            };
            let regex = check_box(ui, palette, &mut self.text.is_regex, "Regex");
            follow_focus(ui, &regex, palette);
            let apply = ui.button("Apply filters");
            follow_focus(ui, &apply, palette);
            asked.applies = apply.clicked();
            let clear = ui.button("Clear filters");
            follow_focus(ui, &clear, palette);
            asked.clears = clear.clicked();
        });
        if filter.text.is_some() && self.text.text.is_empty() && !self.has_applied_text {
            ui.horizontal(|ui| {
                ui.label("A saved text filter is on.");
                let clear = ui.button("Clear text filter");
                follow_focus(ui, &clear, palette);
                asked.clears_text = clear.clicked();
            });
        }
        asked.applies |= entered;
    }

    /// What applying the fields asks for, or nothing if a time cannot be read.
    fn change(
        &mut self,
        filter: &TimelineTab,
        sources: &[(SourceId, String)],
    ) -> Option<TimelineFilterChange> {
        let time = match parse_time_range(&self.from, &self.to) {
            Ok(time) => time,
            Err(error) => {
                self.problem = Some(
                    DisplayText::new(&error.to_string(), 0, 200)
                        .text()
                        .to_owned(),
                );
                return None;
            }
        };
        self.problem = None;
        let sources = applied_sources(filter.sources.as_ref(), sources, &self.toggled);
        let text = if !self.text.text.is_empty() {
            self.has_applied_text = true;
            TextChange::Set(self.text.clone())
        } else if self.has_applied_text {
            self.has_applied_text = false;
            TextChange::Clear
        } else {
            TextChange::Keep
        };
        Some(TimelineFilterChange {
            sources,
            time,
            severity: severity(&self.levels),
            text,
        })
    }
}

/// The filter for the boxes of the levels; `None` if all are on.
fn severity(levels: &[bool; LEVELS]) -> Option<SeverityFilter> {
    if levels.iter().all(|shown| *shown) {
        return None;
    }
    let chosen: Vec<Severity> = Severity::ALL
        .into_iter()
        .zip(levels)
        .filter_map(|(level, shown)| shown.then_some(level))
        .collect();
    let filter = SeverityFilter::of(&chosen);
    Some(if levels[LEVELS - 1] {
        filter.and_unknown()
    } else {
        filter
    })
}
