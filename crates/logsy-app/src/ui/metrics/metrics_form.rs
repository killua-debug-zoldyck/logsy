//! What the Metrics chart reads: up to six metrics, each from a profile
//! field or a named capture, the sources and a range. They act when they are
//! applied, because each change reads the files again. A metric that is
//! refused has its error beside the input that caused it.

use std::collections::BTreeSet;

use eframe::egui::accesskit::Live;
use eframe::egui::{
    Button, ComboBox, Grid, Id, Response, RichText, ScrollArea, TextEdit, Ui, vec2,
};
use logsy_analytics::{MetricSourceSpec, MetricSpec};
use logsy_model::SourceId;

use crate::ui::buttons::add_primary;
use crate::ui::chart::safe;
use crate::ui::entered::is_entered;
use crate::ui::focus_mark::{follow_focus, mark_focus};
use crate::ui::form::{form, row as form_row};
use crate::ui::icons::cross_button;
use crate::ui::source_boxes::{applied_sources, chosen_sources, draw_source_boxes};
use crate::ui::{Palette, sizes};
use crate::{
    MAX_SERIES, MetricInput, MetricsStage, MetricsTab, TabId, Workbench, parse_time_range,
    time_range_input,
};

/// The names of the columns of the table of metrics: the number, then one
/// for each input, then the cross that removes it.
const HEADINGS: [&str; 7] = [
    "",
    "Name",
    "Read from",
    "Field or pattern",
    "Type",
    "Unit",
    "",
];
/// The labels of the options under the table.
const SOURCES: &str = "Sources";
const TIME: &str = "Time";

/// Where a metric's values come from, as the form chooses it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Kind {
    #[default]
    Field,
    Capture,
}

/// One metric as it is entered.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Row {
    name: String,
    kind: Kind,
    field: String,
    pattern: String,
    group: String,
    /// Empty for the field's own type.
    value_type: String,
    unit: String,
}

impl Row {
    fn of(spec: &MetricSpec) -> Self {
        let mut row = Self {
            name: spec.name.clone(),
            value_type: spec.value_type.clone().unwrap_or_default(),
            unit: spec.unit.clone().unwrap_or_default(),
            ..Self::default()
        };
        match &spec.source {
            MetricSourceSpec::Field { name } => row.field.clone_from(name),
            MetricSourceSpec::Capture { pattern, group } => {
                row.kind = Kind::Capture;
                row.pattern.clone_from(pattern);
                row.group.clone_from(group);
            }
        }
        row
    }

    fn spec(&self) -> MetricSpec {
        let given = |text: &str| Some(text.trim().to_owned()).filter(|text| !text.is_empty());
        MetricSpec {
            name: self.name.trim().to_owned(),
            source: match self.kind {
                Kind::Field => MetricSourceSpec::Field {
                    name: self.field.trim().to_owned(),
                },
                Kind::Capture => MetricSourceSpec::Capture {
                    pattern: self.pattern.clone(),
                    group: self.group.trim().to_owned(),
                },
            },
            value_type: given(&self.value_type),
            unit: given(&self.unit),
        }
    }
}

/// What is entered and not applied yet.
#[derive(Default)]
pub(super) struct MetricsForm {
    /// The choice the fields were filled from.
    loaded: Option<(TabId, MetricsTab)>,
    rows: Vec<Row>,
    /// The sources whose box the user changed.
    toggled: BTreeSet<SourceId>,
    from: String,
    to: String,
    /// Why nothing was applied.
    problem: Option<String>,
}

impl MetricsForm {
    pub(super) fn draw(&mut self, ui: &mut Ui, palette: &Palette, workbench: &mut Workbench) {
        let Some(active) = workbench.metrics() else {
            return;
        };
        let tab = active.tab();
        let in_view = active.time_range(active.window().range());
        let refused = match active.stage() {
            MetricsStage::Invalid(problem) => Some(problem.clone()),
            _ => None,
        };
        let Some(choice) = workbench.metrics_choice(tab).cloned() else {
            return;
        };
        self.load(tab, &choice);
        let mut applies = false;
        let mut removed = None;
        let mut errors = Vec::new();
        // The metrics are one table under the names of its columns, which
        // stay when something is typed (P40).
        // A narrow window scrolls the table across instead of widening the
        // tab.
        ScrollArea::horizontal()
            .id_salt("metrics table across")
            .auto_shrink([false, true])
            .show(ui, |ui| {
                Grid::new("metrics table")
                    .num_columns(HEADINGS.len())
                    .spacing(vec2(sizes::GAP, sizes::GAP))
                    .show(ui, |ui| {
                        for heading in HEADINGS {
                            ui.label(RichText::new(heading).color(palette.secondary_text));
                        }
                        ui.end_row();
                        for (index, row) in self.rows.iter_mut().enumerate() {
                            let error = refused
                                .as_ref()
                                .filter(|problem| problem.series == index)
                                .map(|problem| (problem.input, safe(&problem.message)));
                            let asked = draw_row(ui, palette, index, row, error.as_ref());
                            applies |= asked.applies;
                            if asked.removes {
                                removed = Some(index);
                            }
                            if let Some(error) = error {
                                errors.push((index + 1, error));
                            }
                        }
                    });
            });
        for (number, error) in &errors {
            draw_error(ui, palette, *number, error);
        }
        if let Some(index) = removed {
            self.rows.remove(index);
        }
        let room = self.rows.len() < MAX_SERIES;
        let add = ui.add_enabled(room, Button::new("Add a metric"));
        mark_focus(ui, &add, palette);
        if add.clicked() {
            self.rows.push(Row::default());
        }
        ui.add_space(sizes::GROUP_GAP - ui.spacing().item_spacing.y);
        let sources = chosen_sources(workbench);
        form(ui, "metrics options", &[SOURCES, TIME], |ui, _| {
            if !sources.is_empty() {
                form_row(ui, SOURCES, |ui| {
                    draw_source_boxes(
                        ui,
                        palette,
                        ("metrics sources", ""),
                        choice.sources.as_ref(),
                        &sources,
                        &mut self.toggled,
                    );
                });
            }
            form_row(ui, TIME, |ui| {
                ui.horizontal_wrapped(|ui| {
                    let mut field = |ui: &mut Ui, text: &mut String, hint: &str, name: &str| {
                        let field = TextEdit::singleline(text)
                            .id(Id::unique(("metrics option", hint)))
                            .hint_text(hint)
                            .desired_width(sizes::TIME_FIELD);
                        let response = ui.add(field).accessible_name(name);
                        follow_focus(ui, &response, palette);
                        applies |= is_entered(ui, &response);
                    };
                    field(
                        ui,
                        &mut self.from,
                        "From (UTC)",
                        "Chart from this time on, in UTC: YYYY-MM-DD HH:MM",
                    );
                    field(
                        ui,
                        &mut self.to,
                        "Before (UTC)",
                        "Chart before this time, in UTC: YYYY-MM-DD HH:MM",
                    );
                });
            });
        });
        let mut new = None;
        ui.add_space(sizes::GROUP_GAP - ui.spacing().item_spacing.y);
        ui.horizontal_wrapped(|ui| {
            let chart = add_primary(ui, palette, true, "Chart");
            follow_focus(ui, &chart, palette);
            applies |= chart.clicked();
            let this = ui.add_enabled(in_view.is_some(), Button::new("Chart this range"));
            mark_focus(ui, &this, palette);
            if this.clicked() {
                new = Some(MetricsTab {
                    range: in_view,
                    ..choice.clone()
                });
            }
            let whole = ui.button("Whole time");
            follow_focus(ui, &whole, palette);
            if whole.clicked() {
                new = Some(MetricsTab {
                    range: None,
                    ..choice.clone()
                });
            }
        });
        if applies {
            new = self.applied(&choice, &sources);
        }
        if let Some(problem) = &self.problem {
            let label = ui.label(problem);
            ui.ctx()
                .accesskit_node_builder(label.id, |node| node.set_live(Live::Polite));
        }
        if let Some(new) = new {
            workbench.set_metrics_choice(new);
            ui.ctx().request_repaint();
        }
    }

    /// Fills the fields when the choice is another than the one they show.
    fn load(&mut self, tab: TabId, choice: &MetricsTab) {
        if self.loaded.as_ref() == Some(&(tab, choice.clone())) {
            return;
        }
        self.toggled.clear();
        self.rows = choice.series.iter().map(Row::of).collect();
        if self.rows.is_empty() {
            self.rows.push(Row::default());
        }
        (self.from, self.to) = choice.range.map(time_range_input).unwrap_or_default();
        self.problem = None;
        self.loaded = Some((tab, choice.clone()));
    }

    /// What applying the fields asks for, or nothing if a time cannot be read.
    /// Rows with nothing entered are left out.
    fn applied(
        &mut self,
        choice: &MetricsTab,
        sources: &[(SourceId, String)],
    ) -> Option<MetricsTab> {
        let range = match parse_time_range(&self.from, &self.to) {
            Ok(range) => range,
            Err(error) => {
                self.problem = Some(safe(&error.to_string()));
                return None;
            }
        };
        self.problem = None;
        let empty = Row::default();
        let series = self.rows.iter().filter(|row| **row != empty).map(Row::spec);
        Some(MetricsTab {
            sources: applied_sources(choice.sources.as_ref(), sources, &self.toggled),
            series: series.collect(),
            range,
        })
    }
}

/// What the user asks of one row.
#[derive(Default)]
struct RowAsked {
    applies: bool,
    removes: bool,
}

/// Draws metric `index`'s inputs, each followed by `error` if it is the one
/// that caused it.
fn draw_row(
    ui: &mut Ui,
    palette: &Palette,
    index: usize,
    row: &mut Row,
    error: Option<&(MetricInput, String)>,
) -> RowAsked {
    let mut asked = RowAsked::default();
    let number = index + 1;
    // One row of the table: a cell for each column.
    {
        ui.label(format!("{number}."));
        let mut text = |ui: &mut Ui, text: &mut String, input, hint: &str, name: String, width| {
            let field = TextEdit::singleline(text)
                .id(Id::unique(("metric", index, hint)))
                .hint_text(hint)
                .desired_width(f32::INFINITY);
            // Its own width, also in a table that scrolls across, where
            // egui would make it as narrow as it can.
            let response = ui
                .add_sized([width, sizes::CONTROL_HEIGHT], field)
                .accessible_name(name);
            follow_focus(ui, &response, palette);
            asked.applies |= is_entered(ui, &response);
            describe(ui, error, input, &response);
        };
        text(
            ui,
            &mut row.name,
            MetricInput::Name,
            "such as Took",
            format!("Name of metric {number}"),
            sizes::TIME_FIELD,
        );
        let kind = ComboBox::from_id_salt(("metric kind", index))
            .selected_text(match row.kind {
                Kind::Field => "From a field",
                Kind::Capture => "From a capture",
            })
            .show_ui(ui, |ui| {
                for (value, name) in [
                    (Kind::Field, "From a field"),
                    (Kind::Capture, "From a capture"),
                ] {
                    let option = ui.selectable_value(&mut row.kind, value, name);
                    mark_focus(ui, &option, palette);
                }
            });
        let name = format!("Where metric {number} comes from");
        ui.ctx()
            .accesskit_node_builder(kind.response.id, |node| node.set_label(name));
        follow_focus(ui, &kind.response, palette);
        ui.horizontal(|ui| match row.kind {
            Kind::Field => text(
                ui,
                &mut row.field,
                MetricInput::Field,
                "such as took",
                format!("Profile field of metric {number}"),
                sizes::SEARCH_FIELD,
            ),
            Kind::Capture => {
                text(
                    ui,
                    &mut row.pattern,
                    MetricInput::Pattern,
                    "such as took=(?<ms>\\d+)",
                    format!("Regular expression of metric {number}"),
                    sizes::SEARCH_FIELD,
                );
                text(
                    ui,
                    &mut row.group,
                    MetricInput::Group,
                    "Group",
                    format!("Capture group of metric {number}"),
                    sizes::TIME_FIELD / 2.0,
                );
            }
        });
        let types = ComboBox::from_id_salt(("metric type", index))
            .selected_text(match row.value_type.as_str() {
                "" => "As the field",
                other => other,
            })
            .show_ui(ui, |ui| {
                for (value, name) in [
                    ("", "As the field"),
                    ("integer", "integer"),
                    ("float", "float"),
                ] {
                    let option = ui.selectable_value(&mut row.value_type, value.to_owned(), name);
                    mark_focus(ui, &option, palette);
                }
            });
        let name = format!("Type of metric {number}");
        ui.ctx()
            .accesskit_node_builder(types.response.id, |node| node.set_label(name));
        follow_focus(ui, &types.response, palette);
        describe(ui, error, MetricInput::Type, &types.response);
        text(
            ui,
            &mut row.unit,
            MetricInput::Unit,
            "such as ms",
            format!("Unit of metric {number}"),
            sizes::TIME_FIELD / 2.0,
        );
        let remove = cross_button(ui, palette, &format!("Remove metric {number}"));
        asked.removes = remove.clicked();
        ui.end_row();
    }
    asked
}

/// Gives the input `of` the error's message as its description, if it is
/// the one that caused it, so that screen readers find it from the input.
fn describe(ui: &Ui, error: Option<&(MetricInput, String)>, input: MetricInput, of: &Response) {
    let Some((_, message)) = error.filter(|(at, _)| *at == input) else {
        return;
    };
    let description = message.clone();
    ui.ctx()
        .accesskit_node_builder(of.id, |node| node.set_description(description));
}

/// The error of a row, on the line right under its inputs, naming the input
/// that caused it.
fn draw_error(
    ui: &mut Ui,
    palette: &Palette,
    number: usize,
    (input, message): &(MetricInput, String),
) {
    let input = match input {
        MetricInput::Name => "name",
        MetricInput::Field => "profile field",
        MetricInput::Pattern => "pattern",
        MetricInput::Group => "capture group",
        MetricInput::Type => "type",
        MetricInput::Unit => "unit",
    };
    // Said in words too, so that it is not told by colour alone.
    let text = format!("Error in the {input} of metric {number}: {message}");
    let label = ui.colored_label(palette.error, text.clone());
    ui.ctx().accesskit_node_builder(label.id, |node| {
        node.set_label(text);
        node.set_live(Live::Polite);
    });
}
