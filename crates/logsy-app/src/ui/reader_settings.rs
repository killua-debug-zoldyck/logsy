use std::num::NonZeroU64;

use logsy_platform::Settings;

use super::sizes;

/// How log text is drawn, as the user chose it in the Reader settings
///. Every value is within the ranges of [`sizes`], whatever the
/// settings file says: a value outside is clamped, not refused, so that a
/// hand-edited file still gives a readable log.
#[derive(Clone, Debug, PartialEq)]
pub struct ReaderSettings {
    /// The log font the user chose, or `None` for Logsy's own order. Whether
    /// it is installed is known only to the font loader, which falls back to
    /// Consolas and says so.
    log_font: Option<String>,
    font_size: f32,
    line_gap: f32,
    /// Whether long lines wrap at the edge of the view; off by default
    /// (DESIGN.md).
    wraps: bool,
}

impl Default for ReaderSettings {
    fn default() -> Self {
        Self {
            log_font: None,
            font_size: sizes::LOG_TEXT,
            line_gap: sizes::LINE_GAP,
            wraps: false,
        }
    }
}

impl ReaderSettings {
    /// The reader's preferences in `settings`, clamped; the defaults where
    /// none is set.
    pub fn from_settings(settings: &Settings) -> Self {
        let mut reader = Self {
            log_font: settings.log_font.clone(),
            wraps: settings.wrap_lines.unwrap_or(false),
            ..Self::default()
        };
        if let Some(size) = settings.log_font_size {
            reader.set_font_size(as_pixels(size.get()));
        }
        if let Some(gap) = settings.line_gap {
            reader.set_line_gap(as_pixels(gap));
        }
        reader
    }

    /// Puts these preferences into `settings`, leaving the others. A value
    /// equal to its default is stored as not set, so that a later default
    /// is not frozen into the file (ADR 0011).
    pub fn store_in(&self, settings: &mut Settings) {
        let defaults = Self::default();
        settings.log_font = self.log_font.clone();
        settings.log_font_size = (self.font_size != defaults.font_size)
            .then(|| NonZeroU64::new(self.font_size as u64))
            .flatten();
        settings.line_gap = (self.line_gap != defaults.line_gap).then_some(self.line_gap as u64);
        settings.wrap_lines = (self.wraps != defaults.wraps).then_some(self.wraps);
    }

    /// The log font the user chose, if any.
    pub fn log_font(&self) -> Option<&str> {
        self.log_font.as_deref()
    }

    /// Chooses the log font; `None` goes back to Logsy's own order.
    pub fn set_log_font(&mut self, font: Option<String>) {
        self.log_font = font;
    }

    /// The size of log text, in logical pixels.
    pub fn font_size(&self) -> f32 {
        self.font_size
    }

    /// Sets the size of log text, in whole pixels within
    /// [`LOG_TEXT_MIN`](sizes::LOG_TEXT_MIN) to
    /// [`LOG_TEXT_MAX`](sizes::LOG_TEXT_MAX). `NaN` changes nothing.
    pub fn set_font_size(&mut self, size: f32) {
        self.font_size = whole(
            size,
            sizes::LOG_TEXT_MIN,
            sizes::LOG_TEXT_MAX,
            self.font_size,
        );
    }

    /// The space between two lines of log text, in logical pixels.
    pub fn line_gap(&self) -> f32 {
        self.line_gap
    }

    /// Sets the space between lines, in whole pixels within
    /// [`LINE_GAP_MIN`](sizes::LINE_GAP_MIN) to
    /// [`LINE_GAP_MAX`](sizes::LINE_GAP_MAX). `NaN` changes nothing.
    pub fn set_line_gap(&mut self, gap: f32) {
        self.line_gap = whole(gap, sizes::LINE_GAP_MIN, sizes::LINE_GAP_MAX, self.line_gap);
    }

    /// Whether long lines wrap at the edge of the view.
    pub fn wraps(&self) -> bool {
        self.wraps
    }

    /// Switches wrapping on or off.
    pub fn set_wraps(&mut self, wraps: bool) {
        self.wraps = wraps;
    }
}

/// A count of pixels from the settings file. Anything above what a float
/// holds exactly is far above every maximum, so precision does not matter.
fn as_pixels(value: u64) -> f32 {
    value as f32
}

/// `value` rounded to whole pixels and clamped, or `current` for `NaN`,
/// which `f32::clamp` would let through.
fn whole(value: f32, min: f32, max: f32, current: f32) -> f32 {
    if value.is_nan() {
        return current;
    }
    value.round().clamp(min, max)
}
