//! The form of the profile editor: name, time, level, fields and how lines
//! group into events. It edits a [`ProfileForm`]; the editor writes the
//! text from it. An error the engine reports is shown under its field.

use eframe::egui::accesskit::Live;
use eframe::egui::{ComboBox, Id, Response, RichText, TextEdit, Ui};
use logsy_parser::{FieldType, ProfileForm, RecordBoundary, Unit};

use crate::profile_editing::{FieldPart, FormPart};
use crate::ui::Palette;
use crate::ui::choice_row::draw_choice;
use crate::ui::focus_mark::follow_focus;

/// The error to show, and the part of the form it is at.
pub(super) struct FormFault<'a> {
    pub(super) part: FormPart,
    /// The engine's words, with the key and the line.
    pub(super) why: &'a str,
}

/// A field asked to be added or removed, which the editor does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum FieldAsked {
    Add,
    Remove(usize),
}

/// Draws the form into `ui`; what is typed changes `form`. The name takes
/// the keyboard if `takes_focus`. Returns a field to add or remove.
pub(super) fn draw_form(
    ui: &mut Ui,
    palette: &Palette,
    form: &mut ProfileForm,
    fault: Option<&FormFault<'_>>,
    takes_focus: bool,
) -> Option<FieldAsked> {
    let at = |part: FormPart| {
        fault
            .filter(|fault| fault.part == part)
            .map(|fault| fault.why)
    };
    if let Some(why) = at(FormPart::Whole) {
        said(ui, why);
    }
    let name = field(
        ui,
        palette,
        "Name",
        "Name",
        &mut form.name,
        at(FormPart::Name),
    );
    if takes_focus {
        name.request_focus();
    }
    ui.separator();
    ui.label(RichText::new("Time").heading());
    let pattern = "Time pattern, with a group named timestamp";
    field(
        ui,
        palette,
        "Pattern",
        pattern,
        &mut form.time_pattern,
        at(FormPart::TimePattern),
    );
    let format = "Time format, such as %Y-%m-%d %H:%M:%S.%f";
    field(
        ui,
        palette,
        "Format",
        format,
        &mut form.time_format,
        at(FormPart::TimeFormat),
    );
    if form.asks_for_time_zone() {
        let zone = "Time zone of the times, if they have no offset";
        field(
            ui,
            palette,
            "Time zone",
            zone,
            &mut form.time_zone,
            at(FormPart::TimeZone),
        );
    } else if form.reads_offset() {
        ui.weak("The format reads an offset (%z) or Unix seconds (%s): no time zone is needed.");
    }
    ui.separator();
    ui.label(RichText::new("Level").heading());
    let level = "Level pattern, with a group named severity";
    field(
        ui,
        palette,
        "Pattern",
        level,
        &mut form.level_pattern,
        at(FormPart::LevelPattern),
    );
    ui.weak("Words Logsy knows: info, information, warn, warning, err, error, fatal and more.");
    ui.separator();
    let asked = draw_fields(ui, palette, form, &at);
    ui.separator();
    ui.horizontal_wrapped(|ui| {
        let options = [
            (RecordBoundary::EveryLine.name(), "One per line".to_owned()),
            (
                RecordBoundary::TimestampBoundary.name(),
                "Lines without a time join the one above".to_owned(),
            ),
        ];
        let now = form.grouping.clone();
        if let Some(chosen) = draw_choice(ui, palette, "Events:", options, now.as_str()) {
            chosen.clone_into(&mut form.grouping);
        }
    });
    if let Some(why) = at(FormPart::Grouping) {
        said(ui, why);
    }
    asked
}

fn draw_fields<'a>(
    ui: &mut Ui,
    palette: &Palette,
    form: &mut ProfileForm,
    at: &dyn Fn(FormPart) -> Option<&'a str>,
) -> Option<FieldAsked> {
    let mut asked = None;
    ui.horizontal(|ui| {
        ui.label(RichText::new("Fields").heading());
        let add = ui.button("Add a field");
        follow_focus(ui, &add, palette);
        if add.clicked() {
            asked = Some(FieldAsked::Add);
        }
    });
    for (index, one) in form.fields.iter_mut().enumerate() {
        let part = |part| at(FormPart::Field(index, part));
        let number = index + 1;
        ui.label(RichText::new(format!("Field {number}")).color(palette.secondary_text));
        let name = format!("Name of field {number}");
        field(
            ui,
            palette,
            "Name",
            &name,
            &mut one.name,
            part(FieldPart::Name),
        );
        let pattern = format!("Pattern of field {number}, with a group of its name");
        field(
            ui,
            palette,
            "Pattern",
            &pattern,
            &mut one.pattern,
            part(FieldPart::Pattern),
        );
        ui.horizontal_wrapped(|ui| {
            let options = FieldType::ALL.map(|kind| (kind.name(), kind.name().to_owned()));
            let label = format!("Type of field {number}:");
            let now = one.value_type.clone();
            if let Some(kind) = draw_choice(ui, palette, &label, options, now.as_str()) {
                kind.clone_into(&mut one.value_type);
                if !FieldType::from_name(kind).is_some_and(FieldType::is_numeric) {
                    one.unit.clear();
                }
            }
            if FieldType::from_name(&one.value_type).is_some_and(FieldType::is_numeric) {
                draw_unit(ui, palette, number, &mut one.unit);
            }
            let remove = ui.button("Remove");
            let name = format!("Remove field {number}");
            ui.ctx()
                .accesskit_node_builder(remove.id, |node| node.set_label(name));
            follow_focus(ui, &remove, palette);
            if remove.clicked() {
                asked = Some(FieldAsked::Remove(index));
            }
        });
        for part in [part(FieldPart::Type), part(FieldPart::Unit)]
            .into_iter()
            .flatten()
        {
            said(ui, part);
        }
    }
    asked
}

fn draw_unit(ui: &mut Ui, palette: &Palette, number: usize, unit: &mut String) {
    let shown = if unit.is_empty() {
        "no unit"
    } else {
        unit.as_str()
    };
    let combo = ComboBox::from_id_salt(("field unit", number))
        .selected_text(shown.to_owned())
        .show_ui(ui, |ui| {
            let mut option = |ui: &mut Ui, value: &str, name: &str| {
                let chosen = ui.selectable_label(unit == value, name);
                follow_focus(ui, &chosen, palette);
                if chosen.clicked() {
                    value.clone_into(unit);
                }
            };
            option(ui, "", "no unit");
            for one in Unit::ALL {
                option(ui, one.symbol(), one.symbol());
            }
        });
    let name = format!("Unit of field {number}");
    ui.ctx()
        .accesskit_node_builder(combo.response.id, |node| node.set_label(name));
    follow_focus(ui, &combo.response, palette);
}

/// A text field with `shown` beside it, named `label` for screen readers,
/// and the error at it, if any.
fn field(
    ui: &mut Ui,
    palette: &Palette,
    shown: &str,
    label: &str,
    text: &mut String,
    why: Option<&str>,
) -> Response {
    let response = ui
        .horizontal(|ui| {
            ui.label(shown);
            let edit = TextEdit::singleline(text)
                .id(Id::unique(("profile form", label)))
                .hint_text(label)
                .desired_width(ui.available_width());
            ui.add(edit)
        })
        .inner;
    let name = match why {
        Some(why) => format!("{label}. {why}"),
        None => label.to_owned(),
    };
    ui.ctx()
        .accesskit_node_builder(response.id, |node| node.set_label(name));
    follow_focus(ui, &response, palette);
    if let Some(why) = why {
        said(ui, why);
    }
    response
}

/// An error, said by screen readers when it changes.
fn said(ui: &mut Ui, text: &str) {
    let label = ui.label(RichText::new(format!("Mistake: {text}")).strong());
    ui.ctx()
        .accesskit_node_builder(label.id, |node| node.set_live(Live::Polite));
}
