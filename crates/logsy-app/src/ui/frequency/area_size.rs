//! How tall the Events chart area above the log is: a strip or expanded,
//! each with its own height that the splitter changes, for the session only.
//! The log keeps its least height; the area yields to it.

use crate::ui::sizes;

/// The heights of the area; `None` until the user changes one.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct AreaSize {
    expanded: bool,
    strip: Option<f32>,
    full: Option<f32>,
}

impl AreaSize {
    pub(super) fn is_expanded(&self) -> bool {
        self.expanded
    }

    /// Grows the strip into the full chart, or shrinks it back.
    pub(super) fn toggle(&mut self) {
        self.expanded = !self.expanded;
    }

    /// Whether the area is as tall as what it holds: a strip whose height
    /// the user did not set, which gives the rest to the log (P35).
    pub(super) fn fits(&self) -> bool {
        !self.expanded && self.strip.is_none()
    }

    /// The height of the area in `room`, of which the log below keeps
    /// `log`; never below zero. `fit` is how tall a strip's content was
    /// drawn, if it was.
    pub(super) fn height(&self, room: f32, log: f32, fit: Option<f32>) -> f32 {
        let most = (room - log - sizes::SPLITTER).max(0.0);
        let wanted = match fit {
            Some(fit) if self.fits() => fit,
            _ => self.wanted(room),
        };
        wanted.min(most)
    }

    /// Makes the area `by` taller, or shorter if it is negative, from
    /// `height` as it is drawn now; never less than one control.
    pub(super) fn grow(&mut self, height: f32, by: f32) {
        let new = Some((height + by).max(sizes::CONTROL_HEIGHT));
        if self.expanded {
            self.full = new;
        } else {
            self.strip = new;
        }
    }

    fn wanted(&self, room: f32) -> f32 {
        if self.expanded {
            self.full
                .unwrap_or(room * sizes::EVENTS_EXPANDED_SHARE)
                .max(sizes::EVENTS_STRIP)
        } else {
            self.strip.unwrap_or(sizes::EVENTS_STRIP)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_strip_and_the_expanded_chart_keep_their_own_heights() {
        let mut size = AreaSize::default();
        assert_eq!(size.height(1_000.0, 20.0, None), sizes::EVENTS_STRIP);
        size.toggle();
        assert_eq!(size.height(1_000.0, 20.0, None), 800.0);
        size.grow(800.0, -100.0);
        assert_eq!(size.height(1_000.0, 20.0, None), 700.0);
        size.toggle();
        assert_eq!(size.height(1_000.0, 20.0, None), sizes::EVENTS_STRIP);
        size.grow(sizes::EVENTS_STRIP, 24.0);
        assert_eq!(size.height(1_000.0, 20.0, None), sizes::EVENTS_STRIP + 24.0);
    }

    #[test]
    fn a_strip_is_as_tall_as_what_it_holds_until_it_is_resized() {
        let mut size = AreaSize::default();
        assert_eq!(size.height(1_000.0, 20.0, Some(120.0)), 120.0);
        size.grow(120.0, 30.0);
        assert_eq!(size.height(1_000.0, 20.0, Some(120.0)), 150.0);
        size.toggle();
        assert!(size.height(1_000.0, 20.0, Some(120.0)) > 150.0);
    }

    #[test]
    fn the_log_keeps_its_room_and_the_area_yields() {
        let size = AreaSize::default();
        let room = 100.0;
        assert_eq!(size.height(room, 30.0, None), room - 30.0 - sizes::SPLITTER);
        assert_eq!(size.height(10.0, 30.0, None), 0.0);
    }

    #[test]
    fn the_area_is_never_shorter_than_a_control() {
        let mut size = AreaSize::default();
        size.grow(30.0, -500.0);
        assert_eq!(size.height(1_000.0, 20.0, None), sizes::CONTROL_HEIGHT);
    }
}
