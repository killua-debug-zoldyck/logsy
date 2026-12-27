//! Gives the window and egui's own widgets the palette of the system's
//! colours, again whenever High Contrast is switched (ADR 0023).

use eframe::egui::Context;
use logsy_platform::ContrastColours;

use super::{Palette, apply_tokens};
use crate::ContrastWatch;

/// Follows a [`ContrastWatch`]. Without one, the window keeps Neutral violet.
pub(super) struct ContrastFollower {
    watch: Option<ContrastWatch>,
    /// The colours applied last; `None` before the first call.
    applied: Option<Option<ContrastColours>>,
}

impl ContrastFollower {
    pub(super) fn new(watch: Option<ContrastWatch>) -> Self {
        Self {
            watch,
            applied: None,
        }
    }

    /// Follows `watch` from now on, in place of the one before.
    pub(super) fn replace(&mut self, watch: ContrastWatch) {
        self.watch = Some(watch);
    }

    /// Applies the palette to `ctx` if the colours changed since the last
    /// call, and returns it for what Logsy draws itself. The first call always
    /// applies one.
    pub(super) fn follow(&mut self, ctx: &Context) -> Option<Palette> {
        let now = self.watch.as_ref().and_then(ContrastWatch::colours);
        if self.applied == Some(now) {
            return None;
        }
        self.applied = Some(now);
        let palette = Palette::for_system(now.as_ref());
        apply_tokens(ctx, &palette);
        Some(palette)
    }

    /// Stops the watch and waits for its thread.
    pub(super) fn stop(&mut self) {
        self.watch = None;
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Arc, mpsc};
    use std::time::Duration;

    use eframe::egui::Theme;
    use logsy_platform::SystemColour;

    use super::*;
    use crate::UpdateSignal;
    use crate::ui::NEUTRAL_VIOLET;

    const DEADLINE: Duration = Duration::from_secs(10);

    fn theme() -> ContrastColours {
        let grey = |level| SystemColour {
            red: level,
            green: level,
            blue: level,
        };
        ContrastColours {
            background: grey(0),
            text: grey(255),
            hyperlink: grey(200),
            inactive_text: grey(150),
            selected_background: grey(100),
            selected_text: grey(50),
        }
    }

    fn panel_fill(ctx: &Context) -> eframe::egui::Color32 {
        ctx.style_of(Theme::Dark).visuals.panel_fill
    }

    #[test]
    fn without_a_watch_the_first_call_gives_neutral_violet() {
        let ctx = Context::default();
        let mut follower = ContrastFollower::new(None);
        assert_eq!(follower.follow(&ctx), Some(NEUTRAL_VIOLET));
        assert_eq!(panel_fill(&ctx), NEUTRAL_VIOLET.surface);
        assert_eq!(follower.follow(&ctx), None);
    }

    #[test]
    fn a_switched_theme_is_applied_once() {
        let ctx = Context::default();
        let is_on = Arc::new(AtomicBool::new(false));
        let read_on = Arc::clone(&is_on);
        let read = move || Ok(read_on.load(Ordering::SeqCst).then(theme));
        let (woken, wakes) = mpsc::channel();
        let woken = std::sync::Mutex::new(woken);
        let signal = Arc::new(UpdateSignal::new(move || {
            if let Ok(sender) = woken.lock() {
                let _ = sender.send(());
            }
        }));
        let watch = ContrastWatch::start(read, Duration::from_millis(2), Arc::clone(&signal));
        let Ok(watch) = watch else {
            panic!("no thread");
        };
        let mut follower = ContrastFollower::new(Some(watch));
        assert_eq!(follower.follow(&ctx), Some(NEUTRAL_VIOLET));
        is_on.store(true, Ordering::SeqCst);
        assert!(wakes.recv_timeout(DEADLINE).is_ok());
        let high_contrast = Palette::for_system(Some(&theme()));
        assert_eq!(follower.follow(&ctx), Some(high_contrast));
        assert_eq!(panel_fill(&ctx), high_contrast.surface);
        assert_eq!(follower.follow(&ctx), None);
        follower.stop();
        // Without the watch, the designed colours come back.
        assert_eq!(follower.follow(&ctx), Some(NEUTRAL_VIOLET));
    }
}
