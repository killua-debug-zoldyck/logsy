use eframe::egui::{
    Align, Button, Layout, Response, RichText, Role, ScrollArea, Ui, UiBuilder, pos2,
};

use super::focus_mark::mark_focus;
use super::{Palette, sizes};
use crate::{Session, SourceStage, TabId};

/// What the user does with a tab.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum TabAction {
    Show(TabId),
    Close(TabId),
}

/// Draws the tabs in one row, no wider than `room`, that scrolls sideways
/// when there are many. `follow` scrolls it to the tab that is shown.
pub(super) fn draw_tabs(
    ui: &mut Ui,
    palette: &Palette,
    session: &Session,
    follow: bool,
    room: f32,
) -> Option<TabAction> {
    let mut action = None;
    ScrollArea::horizontal().max_width(room).show(ui, |ui| {
        let row = UiBuilder::new()
            .layout(Layout::left_to_right(Align::Center))
            .accessibility_role(Role::TabList)
            .accessibility_label("Open files");
        ui.scope_builder(row, |ui| {
            for (tab, title) in session.tab_titles() {
                let is_shown = session.active() == Some(tab);
                let source = session.tab(tab).and_then(|tab| tab.source());
                let source = source.and_then(|source| session.source(source));
                // In words, because a colour alone would not tell.
                let title = match source.map(|source| source.stage()) {
                    Some(SourceStage::Opening) => format!("Opening: {title}"),
                    Some(SourceStage::Failed { .. }) => format!("Not open: {title}"),
                    Some(SourceStage::Open(file)) if file.changed.is_some() => {
                        format!("Changed: {title}")
                    }
                    Some(SourceStage::Open(_)) | None => title,
                };
                let color = if is_shown {
                    palette.primary_text
                } else {
                    palette.secondary_text
                };
                let title = crate::DisplayText::new(&title, 0, 4096).text().to_owned();
                let text = RichText::new(title.as_str()).color(color);
                let button = Button::selectable(is_shown, text).fill(palette.surface);
                let mut response = ui.add(button);
                ui.ctx().accesskit_node_builder(response.id, |node| {
                    node.set_role(Role::Tab);
                    node.clear_toggled();
                    node.set_selected(is_shown);
                });
                if is_shown {
                    underline(ui, &response, palette);
                    mark_focus(ui, &response, palette);
                }
                if let Some(source) = source {
                    response = response.on_hover_text(
                        crate::DisplayText::new(&source.path().to_string_lossy(), 0, 4096).text(),
                    );
                }
                if response.clicked() {
                    action = Some(TabAction::Show(tab));
                }
                if is_shown && follow {
                    response.scroll_to_me(Some(Align::Center));
                }
                let close_name = format!("Close {title}");
                let close = ui.small_button("x").accessible_name(close_name.as_str());
                if close.on_hover_text(close_name).clicked() || response.middle_clicked() {
                    action = Some(TabAction::Close(tab));
                }
            }
        });
    });
    action
}

/// Marks the tab that is shown with a line, so that it does not depend on the
/// colour of its title alone.
fn underline(ui: &Ui, tab: &Response, palette: &Palette) {
    let mut line = tab.rect;
    line.min = pos2(line.min.x, line.max.y - sizes::FOCUS_LINE);
    ui.painter().rect_filled(line, 0.0, palette.accent);
}
