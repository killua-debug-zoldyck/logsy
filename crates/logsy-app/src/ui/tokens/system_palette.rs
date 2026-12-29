//! The palette of a Windows contrast theme (ADR 0023): only the
//! theme's colours, each text on the background the theme pairs it with.

use logsy_platform::ContrastColours;

use super::palette::rgb;
use super::{HighlightTints, NEUTRAL_VIOLET, Palette};

impl Palette {
    /// The palette for the system's colours: Neutral violet, or that of the
    /// contrast theme that is on.
    ///
    /// With a theme, every background is the window colour and every text the
    /// window text, so severities are told apart by their word and by bold or
    /// underline only, as they are without one. Selections and search matches
    /// are the highlight, with the highlight text on them. Highlight rules
    /// have no tint: their underline or italic sets them apart.
    pub fn for_system(contrast: Option<&ContrastColours>) -> Self {
        let Some(theme) = contrast else {
            return NEUTRAL_VIOLET;
        };
        let background = rgb(theme.background);
        let text = rgb(theme.text);
        let highlight = rgb(theme.selected_background);
        Self {
            background,
            sidebar: background,
            surface: background,
            hover: background,
            border: text,
            accent: rgb(theme.hyperlink),
            selection: highlight,
            primary_text: text,
            secondary_text: text,
            muted_text: rgb(theme.inactive_text),
            information: text,
            warning: text,
            error: text,
            search_match: highlight,
            text_on_selection: Some(rgb(theme.selected_text)),
            highlight: HighlightTints {
                critical: background,
                important: background,
                notice: background,
                positive: background,
            },
            control_edge: Some(text),
            // A contrast theme has only its own colours (ADR 0023).
            shadow: None,
            // Markers and line patterns tell the series apart (DESIGN.md).
            series: [text; 6],
        }
    }
}
