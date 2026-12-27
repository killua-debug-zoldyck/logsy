use eframe::egui::{Event, Ui};

use super::MainView;
use crate::ui::bookmark_messages::{BookmarkMessage, bookmark_message};
use crate::ui::number_text::{grouped, size};

impl MainView {
    /// Puts text that was copied on the clipboard, and says what is not as in
    /// the file.
    pub(super) fn hand_over_copied(&mut self, ui: &Ui) {
        let Some(copied) = self.workbench.take_copied() else {
            return;
        };
        match copied.text {
            Ok(text) => {
                if text.replaced > 0 {
                    self.notices.add(format!(
                        "The copied text is not exactly what the file holds: {} invalid byte \
                         sequences were replaced by U+FFFD.",
                        grouped(text.replaced)
                    ));
                }
                let size = size(text.span.len());
                self.copied = Some((copied.selection, format!("{size} copied")));
                ui.ctx().copy_text(text.text);
            }
            Err(reason) => self.notices.add(format!("Nothing was copied: {reason}")),
        }
    }

    /// A message about bookmarks stays until the next key or click.
    pub(super) fn forget_said(&mut self, ui: &Ui) {
        let is_next = ui.input(|input| {
            input.events.iter().any(|event| {
                matches!(
                    event,
                    Event::Key { pressed: true, .. } | Event::PointerButton { pressed: true, .. }
                )
            })
        });
        if is_next {
            self.said = None;
        }
    }

    pub(super) fn say_about_bookmarks(&mut self, ui: &Ui) {
        let Some(notice) = self.workbench.take_bookmark_notice() else {
            return;
        };
        match bookmark_message(notice) {
            BookmarkMessage::Short(text) => self.said = Some(text),
            BookmarkMessage::Lasting(text) => self.notices.add(text),
        }
        ui.ctx().request_repaint();
    }
}
