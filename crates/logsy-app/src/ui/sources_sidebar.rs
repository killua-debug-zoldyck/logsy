//! The sources sidebar on the left of the log: each open source with its
//! name, size, lines or how far it is indexed, and the one label that says
//! how it is read. Enter or a click on a source opens its setup drawer.
//! Whether it is open lasts for the session only.

use eframe::egui::accesskit::Role;
use eframe::egui::{Frame, Id, Margin, Panel, RichText, ScrollArea, Sense, Ui};
use logsy_model::SourceId;

use super::focus_mark::follow_focus;
use super::number_text::size;
use super::reading_mark::draw_reading_mark;
use super::status_bar::lines;
use super::{Palette, sizes};
use crate::{DisplayText, ReadingLabel, Workbench};

/// Most characters of a name or a reason that are shown.
const NAME: usize = 200;

/// The sidebar's state.
#[derive(Default)]
pub(super) struct SourcesSidebar {
    /// Whether the user closed it.
    is_closed: bool,
}

/// One source as the sidebar draws it.
struct Entry {
    source: SourceId,
    name: String,
    facts: String,
    label: ReadingLabel,
}

impl SourcesSidebar {
    /// Whether the user closed it for the session.
    pub(super) fn is_closed(&self) -> bool {
        self.is_closed
    }

    /// Opens it if it is closed, and closes it if it is open.
    pub(super) fn toggle(&mut self) {
        self.is_closed = !self.is_closed;
    }

    /// Whether it is drawn in a window `width` wide with `workbench`: it is
    /// open, a file is open, and the window is wide enough for it and the
    /// log (#77).
    pub(super) fn is_shown(&self, width: f32, workbench: &Workbench) -> bool {
        !self.is_closed
            && width >= sizes::SIDEBAR_WINDOW
            && !workbench.session().sources().is_empty()
    }

    /// Draws it on the left of what is left of `ui`, if it is shown.
    /// `chosen` is the source whose drawer is open. Returns the source whose
    /// setup the user opens.
    pub(super) fn draw(
        &mut self,
        ui: &mut Ui,
        palette: &Palette,
        workbench: &mut Workbench,
        chosen: Option<SourceId>,
    ) -> Option<SourceId> {
        let width = ui.ctx().content_rect().width();
        if !self.is_shown(width, workbench) {
            return None;
        }
        let entries = entries(workbench);
        let frame = Frame::new()
            .fill(palette.sidebar)
            .inner_margin(Margin::same((2.0 * sizes::SPACE) as i8));
        Panel::left("sources")
            .frame(frame)
            .resizable(true)
            .default_size(sizes::SIDEBAR)
            .min_size(sizes::SIDEBAR_MIN)
            .max_size(width / 3.0)
            .show(ui, |ui| {
                ui.label(RichText::new("Sources").heading());
                ScrollArea::vertical()
                    .id_salt("sources sidebar")
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        let mut opened = None;
                        for entry in &entries {
                            let is_chosen = chosen == Some(entry.source);
                            if draw_entry(ui, palette, entry, is_chosen) {
                                opened = Some(entry.source);
                            }
                        }
                        opened
                    })
                    .inner
            })
            .inner
    }
}

/// The open sources in the order of the session, and asks for the
/// suggestions their labels need.
fn entries(workbench: &mut Workbench) -> Vec<Entry> {
    let ids: Vec<SourceId> = workbench
        .session()
        .sources()
        .iter()
        .map(|source| source.id())
        .collect();
    let mut titles = workbench.session().source_titles();
    ids.into_iter()
        .filter_map(|source| {
            // It asks once, and again only when that can give another answer.
            workbench.suggest_reading(source);
            let label = workbench.reading_label(source)?;
            let facts = workbench
                .source_now(source)
                .map_or_else(String::new, |now| {
                    let lines = lines(now.line_count, now.indexed_bytes, now.source_len);
                    format!("{} · {lines}", size(now.source_len))
                });
            let name = titles.remove(&source).unwrap_or_default();
            Some(Entry {
                source,
                name: safe(&name),
                facts,
                label,
            })
        })
        .collect()
}

/// Draws one source. Returns whether it was opened.
fn draw_entry(ui: &mut Ui, palette: &Palette, entry: &Entry, is_chosen: bool) -> bool {
    let fill = if is_chosen {
        palette.selection
    } else {
        palette.sidebar
    };
    let label = safe(&entry.label.to_string());
    let drawn = Frame::new()
        .fill(fill)
        .corner_radius(sizes::CORNER_RADIUS)
        .inner_margin(Margin::same(sizes::SPACE as i8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            // The whole entry is clicked, not its words.
            ui.style_mut().interaction.selectable_labels = false;
            ui.label(RichText::new(entry.name.as_str()).color(palette.primary_text));
            if !entry.facts.is_empty() {
                ui.label(RichText::new(entry.facts.as_str()).color(palette.secondary_text));
            }
            ui.horizontal_wrapped(|ui| {
                draw_reading_mark(ui, palette, &entry.label);
                ui.label(RichText::new(label.as_str()).color(palette.primary_text));
            });
        });
    let id = Id::unique(("source in sidebar", entry.source));
    let response = ui.interact(drawn.response.rect, id, Sense::click());
    let name = format!(
        "{}, {}{}. Set up how it is read",
        entry.name,
        if entry.facts.is_empty() {
            String::new()
        } else {
            format!("{}, ", entry.facts)
        },
        label
    );
    ui.ctx().accesskit_node_builder(response.id, |node| {
        node.set_role(Role::Button);
        node.set_label(name);
    });
    follow_focus(ui, &response, palette);
    response.clicked()
}

fn safe(text: &str) -> String {
    DisplayText::new(text, 0, NAME).text().to_owned()
}
