//! The time zone and the year of a source, shown when its profile needs
//! them, with the forms a zone can be written in and the year the file was
//! last written. UTC is offered as an explicit choice.

use eframe::egui::style::ScrollAnimation;
use eframe::egui::{Align, Button, Id, Key, RichText, TextEdit, Ui};

use crate::source_reading::ReadingDraft;
use crate::ui::focus_mark::follow_focus;
use crate::ui::{Palette, sizes};

/// The source context and whether its needed fields should come into view.
pub(super) struct TimeFields<'a> {
    pub(super) title: &'a str,
    /// The year the file was last written, as a hint.
    pub(super) file_year: Option<i32>,
    /// Reveal the fields without taking the keyboard from the cards.
    pub(super) reveal: bool,
}

/// Draws the fields that the profile needs. Returns whether Enter was
/// pressed in one, which applies.
pub(super) fn draw_time_fields(
    ui: &mut Ui,
    palette: &Palette,
    fields: &TimeFields<'_>,
    draft: &mut ReadingDraft,
) -> bool {
    let Some(needs) = draft.needs().filter(|needs| needs.time_zone || needs.year) else {
        return false;
    };
    let mut entered = false;
    let time = ui.vertical(|ui| {
    ui.separator();
    ui.label(RichText::new("Time").heading());
    let mut field = |ui: &mut Ui, text: &mut String, id: &str, hint: &str| {
        let edit = TextEdit::singleline(text)
            .id(Id::unique((id, fields.title)))
            .hint_text(hint)
            .desired_width(sizes::ZONE_FIELD);
        let response = ui.add(edit);
        let name = format!("{id} of {}", fields.title);
        ui.ctx()
            .accesskit_node_builder(response.id, |node| node.set_label(name));
        follow_focus(ui, &response, palette);
        entered |= response.lost_focus() && ui.input(|input| input.key_pressed(Key::Enter));
    };
    if needs.time_zone {
        ui.label("Time zone of this file: its times have no offset.");
        ui.horizontal_wrapped(|ui| {
            field(ui, &mut draft.zone, "Time zone", "Time zone");
            let utc = ui.add(Button::selectable(draft.zone.trim() == "UTC", "UTC"));
            let name = format!("UTC: the times of {} are already UTC", fields.title);
            ui.ctx()
                .accesskit_node_builder(utc.id, |node| node.set_label(name));
            follow_focus(ui, &utc, palette);
            if utc.clicked() {
                "UTC".clone_into(&mut draft.zone);
                ui.ctx().request_repaint();
            }
        });
        if let Ok(choice) = draft.choice()
            && let Some(zone) = choice.time_zone
        {
            ui.weak(format!("Times are read as {zone}."));
        }
        ui.weak("Or type an IANA name such as Europe/Berlin, a Windows name, or an offset such as +05:30.");
    }
    if needs.year {
        let hint = match fields.file_year {
            Some(year) => format!("Year (file written {year})"),
            None => "Year".to_owned(),
        };
        ui.label("Year of its first time: its times have no year.");
        field(ui, &mut draft.year, "Year", &hint);
    }
    });
    if fields.reveal {
        time.response
            .scroll_to_me_animation(Some(Align::Min), ScrollAnimation::none());
    }
    entered
}
