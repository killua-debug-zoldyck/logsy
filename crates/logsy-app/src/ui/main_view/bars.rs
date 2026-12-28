//! The bars around the log. Above it, the menu bar, the row of tabs, notices
//! and what happened to the shown file, which scroll in a small window
//! (`ScrolledBars`); below it, the search bar.

use eframe::egui::{Frame, Ui};

use super::MainView;
use crate::command::Action;
use crate::ui::focus_mark::mark_focus;
use crate::ui::lists::ListKind;
use crate::ui::reader_dialog::READER_SETTINGS;
use crate::ui::sizes;

impl MainView {
    /// Draws the bars, leaving `below` for the log.
    pub(super) fn draw_bars(&mut self, ui: &mut Ui, bar: Frame, actions: &[Action], below: f32) {
        let palette = self.palette;
        let mut bars = std::mem::take(&mut self.bars);
        bars.show(ui, below, |ui| {
            // The bars touch, as panels do.
            ui.spacing_mut().item_spacing.y = 0.0;
            draw_bar(ui, bar, |ui| self.draw_menus(ui));
            self.workspace.act(ui, actions, &mut self.workbench);
            let has_tabs = !self.workbench.session().tabs().is_empty();
            if has_tabs || self.workspace.has_row(&self.workbench) {
                draw_bar(ui, bar, |ui| {
                    self.draw_tab_row(ui);
                    self.workspace.draw_path(ui, &palette, &mut self.workbench);
                });
            }
            if !self.notices.is_empty() {
                let done = draw_bar(ui, bar, |ui| self.notices.draw(ui));
                if done.shows_skipped {
                    let list = ListKind::Skipped;
                    self.lists.show(list, &self.workbench, &mut self.recent);
                }
            }
            if let Some(view) = self.workbench.view()
                && self.live.has_notices(&view)
            {
                let tab = view.tab;
                let retry = draw_bar(ui, bar, |ui| self.live.draw_notices(ui, &view));
                if retry {
                    self.workbench.retry(tab);
                }
            }
        });
        self.bars = bars;
    }

    /// Draws the search bar below the log that is shown, above the results.
    pub(super) fn draw_search(&mut self, ui: &mut Ui, bar: Frame) {
        if self.workbench.view().is_none() {
            self.search.hide();
            return;
        }
        let palette = self.palette;
        let asked = self.search.draw(ui, bar, &palette, &mut self.workbench);
        if asked.to_results {
            let list = ListKind::Results;
            self.lists.show(list, &self.workbench, &mut self.recent);
        }
    }

    /// The workspace, the tabs, then what acts on the log that is shown:
    /// following it, and the highlight rules and reader settings of all logs.
    fn draw_tab_row(&mut self, ui: &mut Ui) {
        let palette = self.palette;
        // What does not fit goes to a second line, so that none is lost.
        ui.horizontal_wrapped(|ui| {
            self.workspace
                .draw_status(ui, &palette, &mut self.workbench);
            if !self.workbench.session().tabs().is_empty() {
                // The tabs leave room for the log's controls, unless they
                // would be too narrow; the controls go below them then.
                let room = ui.available_width() - self.tools_width;
                let fits = room >= sizes::LIST_NAME;
                self.draw_tabs(ui, if fits { room } else { ui.available_width() });
                if !fits {
                    ui.end_row();
                }
            }
            let Some(mut view) = self.workbench.view() else {
                self.tools_width = 0.0;
                return;
            };
            // Space between the tabs and the tools, and a line between what
            // acts on the shown log (Follow) and what acts on all logs.
            ui.add_space(3.0 * sizes::SPACE);
            let tools = ui.horizontal(|ui| {
                self.live.draw_follow(ui, &palette, &mut view);
                ui.separator();
                let highlights = ui.button("Highlights");
                mark_focus(ui, &highlights, &palette);
                let highlights = highlights.on_hover_text("Highlight rules, for all logs");
                let reader = ui.button(READER_SETTINGS);
                mark_focus(ui, &reader, &palette);
                let reader = reader.on_hover_text(
                    "The log font, its size, the line spacing and wrapping, for all logs",
                );
                (highlights.clicked(), reader.clicked())
            });
            self.tools_width = tools.response.rect.width() + ui.spacing().item_spacing.x;
            let (highlights, reader) = tools.inner;
            if highlights {
                self.highlights.open(&self.workbench);
            }
            if reader {
                self.reader.open();
            }
        });
    }
}

/// One bar across the whole width, with the line below it that egui's top
/// panels draw, in the room they keep for it.
fn draw_bar<R>(ui: &mut Ui, frame: Frame, contents: impl FnOnce(&mut Ui) -> R) -> R {
    let line = ui.visuals().widgets.noninteractive.bg_stroke;
    let mut frame = frame;
    let width = line.width.round() as i8;
    frame.outer_margin.bottom = frame.outer_margin.bottom.saturating_add(width);
    let shown = frame.show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        contents(ui)
    });
    let place = shown.response.rect;
    let at = place.bottom() - 0.5 * line.width;
    ui.painter().hline(place.x_range(), at, line);
    shown.inner
}
