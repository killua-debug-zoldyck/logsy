//! The room of the bars above the log (#77): in a small window they scroll
//! rather than push the log, the list and the status bar out of the window,
//! and the control that gets the keyboard among them is scrolled into view.

use eframe::egui::{Id, ScrollArea, Ui};

/// The bars' scrolled area, from one frame to the next.
#[derive(Default)]
pub(super) struct ScrolledBars {
    /// The height that the bars took in the last frame, all of them shown.
    height: f32,
    /// What had the keyboard in the last frame.
    focus: Option<Id>,
}

impl ScrolledBars {
    /// The height the bars asked for in the last frame.
    pub(super) fn height(&self) -> f32 {
        self.height
    }

    /// Draws `bars` at the top of what is left of `ui`, leaving at least
    /// `below` for what comes under them.
    pub(super) fn show<R>(
        &mut self,
        ui: &mut Ui,
        below: f32,
        bars: impl FnOnce(&mut Ui) -> R,
    ) -> R {
        let most = (ui.available_height() - below).max(0.0);
        // Nothing between the bars and what follows, as with panels.
        let spacing = ui.spacing().item_spacing.y;
        ui.spacing_mut().item_spacing.y = 0.0;
        let shown = ScrollArea::vertical()
            .id_salt("bars above the log")
            .max_height(most)
            .auto_shrink([false, true])
            .show(ui, |ui| {
                let drawn = bars(ui);
                let focus = ui.memory(|memory| memory.focused());
                if focus != self.focus
                    && let Some(rect) = focus
                        .and_then(|id| ui.ctx().read_response(id))
                        .map(|r| r.rect)
                    && ui.min_rect().contains_rect(rect)
                {
                    ui.scroll_to_rect(rect, None);
                }
                self.focus = focus;
                drawn
            });
        ui.spacing_mut().item_spacing.y = spacing;
        self.height = shown.content_size.y;
        shown.inner
    }
}
